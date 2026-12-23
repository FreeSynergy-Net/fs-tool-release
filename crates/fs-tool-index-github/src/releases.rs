//! Pattern: Adapter (the releases of the org behind the generator: the list, the tag checks, the downloads and the attestations of one run; every
//! failure of the API fails the whole run, every semantic refusal is named and leaves only that release or asset out).

use serde_json::Value;

use fs_tool_index_generator::{valid_name, AcceptedWorkflow, Asset, Release, RepoFacts};

use crate::attestation::GhAttestations;
use crate::download::{check_api_path, Downloads, GhDownloader, MAX_CRATE_BYTES};
use crate::gh::{run_cleared, Gh};

/// The org whose repos are listed (a floor in code).
pub const ORG: &str = "FreeSynergy-Net";

/// Something that got no row, with the floor that refused it (for the run report).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    /// `Owner/name`.
    pub repo: String,
    /// The tag (empty for a whole repo).
    pub tag: String,
    /// What was refused and why.
    pub what: String,
}

/// Everything one run found.
#[derive(Debug, Default)]
pub struct Collected {
    /// The releases with at least one attested asset (assets carry their log time and run).
    pub releases: Vec<Release>,
    /// What was left out.
    pub refusals: Vec<Refusal>,
    /// The downloaded files (the bytes the digests were taken from).
    pub downloads: Downloads,
}

/// The releases of the org read through `gh`.
#[derive(Debug)]
pub struct GhReleases {
    gh: Gh,
    accepted: Vec<AcceptedWorkflow>,
}

fn text<'a>(value: &'a Value, key: &str) -> Result<&'a str, String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("an API answer has no {key}"))
}

fn flag(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(false)
}

/// Splits a tag: `v<version>` is a lockstep tag (no crate), `<crate>-v<version>` a per-crate tag; `None` for anything else.
fn split_tag(tag: &str) -> Option<(Option<&str>, &str)> {
    if let Some(version) = tag
        .strip_prefix('v')
        .filter(|v| v.starts_with(|c: char| c.is_ascii_digit()))
    {
        return Some((None, version));
    }
    let at = tag.rfind("-v")?;
    let (krate, version) = (&tag[..at], &tag[at + 2..]);
    (!krate.is_empty() && version.starts_with(|c: char| c.is_ascii_digit()))
        .then_some((Some(krate), version))
}

/// Splits `<crate>-<version>.crate` for the version of the tag; `None` when the name does not have exactly that shape.
fn crate_name(asset: &str, version: &str) -> Option<String> {
    let name = asset
        .strip_suffix(&format!("-{version}.crate"))
        .filter(|n| valid_name(n))?;
    Some(name.to_string())
}

impl GhReleases {
    /// Releases attested by the workflows of `accepted`.
    #[must_use]
    pub fn new(gh: Gh, accepted: Vec<AcceptedWorkflow>) -> Self {
        Self { gh, accepted }
    }

    fn api(&self, path: &str, paginate: bool) -> Result<Value, String> {
        check_api_path(path)?;
        let mut args = vec!["api", "-H", "Accept: application/vnd.github+json"];
        if paginate {
            args.extend(["--paginate", "--slurp"]);
        }
        args.push(path);
        let json = run_cleared(self.gh.command(&args), &format!("gh api {path}"))?;
        let value: Value =
            serde_json::from_str(&json).map_err(|e| format!("{path}: not JSON: {e}"))?;
        if paginate {
            // `--slurp` gives one array of pages; every page must be an array
            let pages = value
                .as_array()
                .ok_or_else(|| format!("{path}: no pages"))?;
            let mut all = Vec::new();
            for page in pages {
                all.extend(
                    page.as_array()
                        .ok_or_else(|| format!("{path}: a page is not a list"))?
                        .clone(),
                );
            }
            Ok(Value::Array(all))
        } else {
            Ok(value)
        }
    }

    /// The commit an ANNOTATED tag points to; `Err` is an API failure, `Ok(Err(why))` a refusal (lightweight tag, or not an annotated tag object).
    fn tag_commit(&self, slug: &str, tag: &str) -> Result<Result<String, String>, String> {
        let reference = self.api(&format!("repos/{slug}/git/ref/tags/{tag}"), false)?;
        let object = reference.get("object").ok_or("the tag ref has no object")?;
        if text(object, "type")? != "tag" {
            return Ok(Err("the tag is not annotated".into()));
        }
        let tag_object = self.api(
            &format!("repos/{slug}/git/tags/{}", text(object, "sha")?),
            false,
        )?;
        let target = tag_object
            .get("object")
            .ok_or("the tag object has no target")?;
        if text(target, "type")? != "commit" {
            return Ok(Err("the tag does not point to a commit".into()));
        }
        Ok(Ok(text(target, "sha")?.to_string()))
    }

    /// Is the commit on main? `compare/<commit>...main` says `ahead` or `identical` when it is; `behind` and `diverged` mean it is NOT.
    fn on_main(&self, slug: &str, commit: &str) -> Result<bool, String> {
        let answer = self.api(&format!("repos/{slug}/compare/{commit}...main"), false)?;
        Ok(matches!(text(&answer, "status")?, "ahead" | "identical"))
    }

    /// Lists, downloads and attests every release of every repo of the org.
    ///
    /// # Errors
    /// Any failure of the API (listing, tag, compare): there is no partial index. A refused release or asset is NOT an error; it is in
    /// [`Collected::refusals`].
    pub fn collect(&self, downloader: &GhDownloader) -> Result<Collected, String> {
        let mut out = Collected::default();
        let repos = self.api(&format!("orgs/{ORG}/repos?per_page=100&type=all"), true)?;
        for repo in repos.as_array().into_iter().flatten() {
            let slug = text(repo, "full_name")?.to_string();
            if !crate::download::valid_slug(&slug) {
                return Err(format!("{slug:?} is not a repo of {ORG}"));
            }
            let facts = RepoFacts {
                slug: slug.clone(),
                id: repo
                    .get("id")
                    .and_then(Value::as_u64)
                    .ok_or("a repo has no numeric id")?,
                fork: flag(repo, "fork"),
                archived: flag(repo, "archived"),
            };
            if facts.fork || facts.archived {
                out.refuse(&slug, "", "a fork or an archived repo gets no row");
                continue;
            }
            let releases = self.api(&format!("repos/{slug}/releases?per_page=100"), true)?;
            for release in releases.as_array().into_iter().flatten() {
                self.one_release(downloader, &facts, release, &mut out)?;
            }
        }
        Ok(out)
    }

    fn one_release(
        &self,
        downloader: &GhDownloader,
        facts: &RepoFacts,
        release: &Value,
        out: &mut Collected,
    ) -> Result<(), String> {
        let slug = facts.slug.as_str();
        let tag = text(release, "tag_name")?.to_string();
        let crates: Vec<&Value> = release
            .get("assets")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|a| {
                a.get("name").and_then(Value::as_str).is_some_and(|n| {
                    std::path::Path::new(n)
                        .extension()
                        .is_some_and(|e| e == "crate")
                })
            })
            .collect();
        if crates.is_empty() {
            return Ok(());
        }
        // our release step publishes every library release as a GitHub pre-release (working versions): that flag decides nothing; a draft and
        // a SemVer pre-release version (`-` in the version, the rule of plan.py) get no row
        if flag(release, "draft") {
            out.refuse(slug, &tag, "a draft gets no row");
            return Ok(());
        }
        let Some((tag_crate, version)) = split_tag(&tag) else {
            out.refuse(
                slug,
                &tag,
                "the tag is not v<version> or <crate>-v<version>",
            );
            return Ok(());
        };
        if version.contains('-') {
            out.refuse(slug, &tag, "a SemVer pre-release version gets no row");
            return Ok(());
        }
        let commit = match self.tag_commit(slug, &tag)? {
            Ok(commit) => commit,
            Err(why) => {
                out.refuse(slug, &tag, &why);
                return Ok(());
            }
        };
        if !self.on_main(slug, &commit)? {
            out.refuse(slug, &tag, "the tag commit is not on main");
            return Ok(());
        }
        let mut built = Release {
            repo: facts.clone(),
            tag: tag.clone(),
            tag_commit: commit,
            attested_at: 0,
            assets: Vec::new(),
        };
        let pending = Self::download_all(downloader, &built, &crates, (tag_crate, version), out)?;
        self.attest_all(&mut built, pending, out);
        built.attested_at = built
            .assets
            .iter()
            .map(|a| a.attested_at)
            .min()
            .unwrap_or(0);
        if !built.assets.is_empty() {
            out.releases.push(built);
        }
        Ok(())
    }
}

impl GhReleases {
    /// Downloads every `.crate` asset of a release that has the shape of its tag (and the size); the others are refused by name.
    fn download_all(
        downloader: &GhDownloader,
        built: &Release,
        crates: &[&Value],
        (tag_crate, version): (Option<&str>, &str),
        out: &mut Collected,
    ) -> Result<Vec<Asset>, String> {
        let (slug, tag) = (built.repo.slug.as_str(), built.tag.as_str());
        let mut pending = Vec::new();
        for asset in crates {
            let file = text(asset, "name")?;
            let Some(name) = crate_name(file, version).filter(|n| tag_crate.is_none_or(|c| c == n))
            else {
                out.refuse(
                    slug,
                    tag,
                    &format!("{file}: not <crate>-{version}.crate of this tag"),
                );
                continue;
            };
            if asset
                .get("size")
                .and_then(Value::as_u64)
                .is_none_or(|size| size > MAX_CRATE_BYTES)
            {
                out.refuse(slug, tag, &format!("{file}: no size, or over the cap"));
                continue;
            }
            let id = asset
                .get("id")
                .and_then(Value::as_u64)
                .ok_or("an asset has no id")?;
            let got = match downloader.fetch(&format!("repos/{slug}/releases/assets/{id}"), file) {
                Ok(got) => got,
                Err(why) => {
                    out.refuse(slug, tag, &format!("{file}: {why}"));
                    continue;
                }
            };
            let entry = Asset {
                name: name.clone(),
                version: version.to_string(),
                sha256: got.sha256.clone(),
                attested_at: 0,
                run_uri: String::new(),
            };
            out.downloads.0.insert((name, version.to_string()), got);
            pending.push(entry);
        }
        Ok(pending)
    }

    /// Attests every downloaded asset; the ones that pass go into the release with their time and run, the others are refused by name.
    fn attest_all(&self, built: &mut Release, pending: Vec<Asset>, out: &mut Collected) {
        for mut asset in pending {
            let attest =
                GhAttestations::new(self.gh.clone(), &out.downloads, self.accepted.clone());
            match attest.attest(built, &asset) {
                Ok(checked) => {
                    asset.attested_at = checked.time;
                    asset.run_uri = checked.run_uri;
                    built.assets.push(asset);
                }
                Err(why) => out.refuse(
                    &built.repo.slug,
                    &built.tag,
                    &format!("{}: {why}", asset.name),
                ),
            }
        }
    }
}

impl Collected {
    fn refuse(&mut self, repo: &str, tag: &str, what: &str) {
        self.refusals.push(Refusal {
            repo: repo.into(),
            tag: tag.into(),
            what: what.into(),
        });
    }
}
