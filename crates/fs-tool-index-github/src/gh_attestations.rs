//! Pattern: Adapter (the object behind the trait `Attestations`: asks `gh attestation verify` for one downloaded `.crate` and hands the JSON to
//! the checks of `attestation.rs`; the exit code alone is never trusted).

use std::path::Path;

use fs_tool_index_generator::{AcceptedWorkflow, Asset, Attestations, FormerNames, Release};

use crate::attestation::Checked;
use crate::attestation::{
    check_result, entry_count, listed_count, Expect, HOSTNAME, LIST_PAGE, OIDC_ISSUER,
    PREDICATE_TYPE,
};
use crate::download::Downloads;
use crate::gh::Gh;
use crate::signer::Signer;

/// The attestations of one run: the downloads of e1 (the file that was hashed), the accepted tool releases, and the `gh` to ask.
#[derive(Debug)]
pub struct GhAttestations<'a> {
    gh: Gh,
    downloads: &'a Downloads,
    accepted: Vec<AcceptedWorkflow>,
    former: FormerNames,
}

impl<'a> GhAttestations<'a> {
    /// Attestations checked against `accepted` (the list read from origin/main; an empty list accepts nothing).
    #[must_use]
    pub fn new(gh: Gh, downloads: &'a Downloads, accepted: Vec<AcceptedWorkflow>) -> Self {
        Self {
            gh,
            downloads,
            accepted,
            former: FormerNames::default(),
        }
    }

    /// The former names of renamed repos (`data/former-repo-names.toml`): without them a certificate must name the current slug of the repo.
    #[must_use]
    pub fn with_former(mut self, former: FormerNames) -> Self {
        self.former = former;
        self
    }

    /// The first line of `gh --version`, for the run report.
    ///
    /// # Errors
    /// `gh` cannot be started or prints nothing.
    pub fn gh_version(&self) -> Result<String, String> {
        let out = self
            .gh
            .command(&["--version"])
            .env_clear()
            .output()
            .map_err(|e| format!("gh could not start: {e}"))?;
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .next()
            .map(str::to_string)
            .filter(|l| !l.is_empty())
            .ok_or_else(|| "gh printed no version".into())
    }

    fn ask(
        &self,
        file: &Path,
        release: &Release,
        signer: &AcceptedWorkflow,
        repo: &str,
    ) -> Result<String, String> {
        let file_arg = file.to_str().ok_or("the file path is not UTF-8")?;
        let source_ref = format!("refs/tags/{}", release.tag);
        let command = self.gh.command(&[
            "attestation",
            "verify",
            file_arg,
            "--repo",
            repo,
            "--signer-workflow",
            &signer.workflow(),
            "--signer-digest",
            &signer.sha,
            "--source-ref",
            &source_ref,
            "--source-digest",
            &release.tag_commit,
            "--predicate-type",
            PREDICATE_TYPE,
            "--cert-oidc-issuer",
            OIDC_ISSUER,
            "--hostname",
            HOSTNAME,
            "--deny-self-hosted-runners",
            "--format",
            "json",
            "--limit",
            "100",
        ]);
        // the cleared environment passes only the token: no GH_HOST, no GH_REPO, nothing that could point `gh` elsewhere
        crate::gh::run_cleared(command, "gh attestation verify")
    }

    /// The number of attestations the API lists for the digest of the asset: `gh attestation verify` drops attestations that do not match the
    /// policy, so only this list shows a second one of another signer.
    fn listed(&self, release: &Release, sha256: &str) -> Result<usize, String> {
        if !crate::download::valid_slug(&release.repo.slug) {
            return Err(format!("{:?} is not a repo of our org", release.repo.slug));
        }
        let path = format!(
            "repos/{}/attestations/sha256:{sha256}?per_page={LIST_PAGE}",
            release.repo.slug
        );
        let json = crate::gh::run_cleared(
            self.gh
                .command(&["api", "-H", "Accept: application/vnd.github+json", &path]),
            "gh api attestations",
        )?;
        let count = listed_count(&json)?;
        if count >= LIST_PAGE {
            return Err("the attestation list may have a second page: refused".into());
        }
        Ok(count)
    }

    /// Verifies the downloaded file of `asset` and returns the signed log time.
    ///
    /// # Errors
    /// No accepted release workflow, no download, a digest that differs from the asset, `gh` refuses, or a floor of [`check_result`] fails.
    pub fn attest(&self, release: &Release, asset: &Asset) -> Result<Checked, String> {
        if self.accepted.is_empty() {
            return Err("no accepted release workflow is listed: no attested row".into());
        }
        let key = (asset.name.clone(), asset.version.clone());
        let downloaded = self
            .downloads
            .0
            .get(&key)
            .ok_or("the asset was not downloaded")?;
        if downloaded.sha256 != asset.sha256 {
            return Err("the downloaded digest is not the digest of the asset".into());
        }
        let former = self.former.former_of(&release.repo.slug, release.repo.id)?;
        // the current slug first, then every former one: `gh` compares the certificate's source repo with `--repo`, so a certificate made before the
        // rename is asked with the former slug (the JSON re-check accepts it only for this repo id and this org)
        let mut repos = vec![release.repo.slug.clone()];
        repos.extend(former.iter().cloned());
        let mut last = String::from("no listed signer");
        for (pair, repo) in self
            .accepted
            .iter()
            .flat_map(|pair| repos.iter().map(move |repo| (pair, repo)))
        {
            let expect = Expect {
                repo_slug: release.repo.slug.clone(),
                repo_id: release.repo.id,
                version: asset.version.clone(),
                tag: release.tag.clone(),
                tag_commit: release.tag_commit.clone(),
                subject_name: format!("{}-{}.crate", asset.name, asset.version),
                sha256: downloaded.sha256.clone(),
                // ONLY the pair `gh` is asked about: a certificate of another listed signer does not pass this ask
                signers: vec![Signer {
                    workflow: pair.workflow(),
                    tag: pair.tag.clone(),
                    sha: pair.sha.clone(),
                }],
                former_slugs: former.clone(),
                org_id: self.former.org_id,
            };
            match self
                .ask(&downloaded.path, release, pair, repo)
                .and_then(|json| {
                    let checked = check_result(&json, &expect)?;
                    let listed = self.listed(release, &expect.sha256)?;
                    if listed == entry_count(&json) {
                        Ok(checked)
                    } else {
                        Err(format!(
                            "the digest has {listed} attestations but {} verified: another signer attested it too",
                            entry_count(&json)
                        ))
                    }
                })
            {
                Ok(checked) => return Ok(checked),
                Err(e) => last = e,
            }
        }
        Err(last)
    }
}

impl Attestations for GhAttestations<'_> {
    fn verified(&self, release: &Release, asset: &Asset) -> Result<String, String> {
        let checked = self.attest(release, asset)?;
        if checked.time != asset.attested_at {
            return Err(format!(
                "the signed log time {} is not the time {} the asset carries",
                checked.time, asset.attested_at
            ));
        }
        if checked.run_uri != asset.run_uri {
            return Err(format!(
                "the attesting run {} is not the run {} the asset carries",
                checked.run_uri, asset.run_uri
            ));
        }
        Ok(checked.signer_commit)
    }
}
