//! Pattern: Adapter (the attestation of one `.crate` asset behind the trait `Attestations`: `gh attestation verify` does the cryptography, this file
//! pins every flag as a constant and then RE-CHECKS every value in the JSON it printed; the exit code alone is never trusted).

use std::path::Path;
use std::process::Stdio;

use fs_tool_index_generator::{AcceptedWorkflow, Asset, Attestations, Release};

use crate::download::Downloads;
use crate::gh::Gh;

/// The ONE signer: the workflow file that holds the `attest` job of the tool (a floor in code, never data).
pub const SIGNER_WORKFLOW: &str = "FreeSynergy-Net/fs-tool-release/.github/workflows/release.yml";
/// The only predicate type accepted.
pub const PREDICATE_TYPE: &str = "https://slsa.dev/provenance/v1";
/// The only OIDC issuer accepted.
pub const OIDC_ISSUER: &str = "https://token.actions.githubusercontent.com";
/// The only host accepted.
pub const HOSTNAME: &str = "github.com";

/// The part of stderr of `gh` kept in a failure message.
const STDERR_TAIL: usize = 1000;
/// The page size of the attestation list (a full page is refused: a second page could hide one).
const LIST_PAGE: usize = 100;

/// What the attestation of one asset must say; every field comes from OUR side (the release object and the streamed digest), never from the JSON.
#[derive(Clone, Debug)]
pub struct Expect {
    /// `Owner/name` of the source repo.
    pub repo_slug: String,
    /// The numeric id of the source repo.
    pub repo_id: u64,
    /// The crate version (the ref must be `refs/tags/v<version>`).
    pub version: String,
    /// The commit the tag points to.
    pub tag_commit: String,
    /// `<name>-<version>.crate`.
    pub subject_name: String,
    /// The streamed sha256 of the file.
    pub sha256: String,
    /// The shas of the accepted tool releases (listed pairs).
    pub signer_shas: Vec<String>,
}

fn text<'a>(v: &'a serde_json::Value, key: &str) -> Result<&'a str, String> {
    v.get(key)
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| format!("the attestation has no {key}"))
}

fn same(what: &str, got: &str, want: &str) -> Result<(), String> {
    if got == want {
        Ok(())
    } else {
        Err(format!("{what} is {got:?}, expected {want:?}"))
    }
}

/// Seconds since 1970 of an RFC 3339 time with `Z` or any `+hh:mm` offset (`2026-12-23T10:11:12Z`, fractions cut); anything else is an error.
fn epoch(stamp: &str) -> Result<u64, String> {
    let bad = || format!("{stamp:?} is not an RFC 3339 time");
    let bytes = stamp.as_bytes();
    if bytes.len() < 20
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes[10] != b'T'
        || bytes[13] != b':'
        || bytes[16] != b':'
    {
        return Err(bad());
    }
    let field = |range: std::ops::Range<usize>| {
        stamp
            .get(range)
            .and_then(|t| t.parse::<i64>().ok())
            .ok_or_else(bad)
    };
    let (year, month, day, hour, minute, second) = (
        field(0..4)?,
        field(5..7)?,
        field(8..10)?,
        field(11..13)?,
        field(14..16)?,
        field(17..19)?,
    );
    let mut rest = &stamp[19..];
    if let Some(fraction) = rest.strip_prefix('.') {
        let digits = fraction.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 {
            return Err(bad());
        }
        rest = &fraction[digits..];
    }
    // the zone: `Z` or an offset `+hh:mm` / `-hh:mm` (gh prints the machine's local zone); the result is always UTC
    let offset_seconds: i64 = if rest == "Z" {
        0
    } else {
        let sign = match rest.as_bytes().first() {
            Some(b'+') => 1,
            Some(b'-') => -1,
            _ => return Err(bad()),
        };
        let zone = &rest[1..];
        let valid = zone.len() == 5
            && zone.as_bytes()[2] == b':'
            && zone[..2].bytes().all(|c| c.is_ascii_digit())
            && zone[3..].bytes().all(|c| c.is_ascii_digit());
        let (zone_hour, zone_minute) = (
            zone.get(..2).and_then(|t| t.parse::<i64>().ok()),
            zone.get(3..).and_then(|t| t.parse::<i64>().ok()),
        );
        match (valid, zone_hour, zone_minute) {
            (true, Some(h), Some(m)) if h <= 23 && m <= 59 => sign * (h * 3600 + m * 60),
            _ => return Err(bad()),
        }
    };
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return Err(bad());
    }
    // days from civil (Howard Hinnant)
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let doy = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(days * 86_400 + hour * 3600 + minute * 60 + second - offset_seconds)
        .map_err(|_| bad())
}

/// How many attestations a `gh attestation verify` output holds (0 when it is not an array).
#[must_use]
pub fn entry_count(json: &str) -> usize {
    serde_json::from_str::<serde_json::Value>(json)
        .ok()
        .and_then(|v| v.as_array().map(Vec::len))
        .unwrap_or(0)
}

/// How many attestations the API lists for a digest (the answer of `repos/<slug>/attestations/sha256:<digest>`).
///
/// # Errors
/// Not JSON, or no `attestations` array.
pub fn listed_count(json: &str) -> Result<usize, String> {
    let all: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("the attestation list is not JSON: {e}"))?;
    all.get("attestations")
        .and_then(serde_json::Value::as_array)
        .map(Vec::len)
        .ok_or_else(|| "the attestation list has no `attestations` array".into())
}

/// The earliest verified transparency-log time of one result; a TSA time or none is an error.
fn tlog_time(result: &serde_json::Value) -> Result<u64, String> {
    let stamps = result
        .get("verifiedTimestamps")
        .and_then(serde_json::Value::as_array)
        .ok_or("no verified timestamp")?;
    stamps
        .iter()
        .filter(|t| t.get("type").and_then(serde_json::Value::as_str) == Some("Tlog"))
        .map(|t| epoch(text(t, "timestamp")?))
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .min()
        .ok_or_else(|| "no verified transparency-log timestamp (a TSA time is not enough)".into())
}

/// What a verified attestation says that the index keeps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checked {
    /// The signed transparency-log time.
    pub time: u64,
    /// The workflow run (`runInvocationURI`, with its attempt) that attested the asset.
    pub run_uri: String,
}

/// Checks the JSON that `gh attestation verify --format json` printed: EVERY attestation in it must pass every floor (a second valid one from a
/// signer that is not listed refuses the asset). Returns the signed transparency-log time (the earliest verified `Tlog` timestamp of the entries;
/// all entries must carry one; a TSA time or none is red; never the tagger date).
///
/// # Errors
/// The first floor that failed, in words.
pub fn check_result(json: &str, expect: &Expect) -> Result<Checked, String> {
    let all: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("the verify output is not JSON: {e}"))?;
    let entries = all
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or("the verify output holds no attestation")?;
    let mut time: Option<u64> = None;
    let mut run_uri: Option<String> = None;
    for entry in entries {
        let result = entry
            .get("verificationResult")
            .ok_or("an attestation has no verificationResult")?;
        let statement = result
            .get("statement")
            .ok_or("an attestation has no statement")?;
        same(
            "the predicate type",
            text(statement, "predicateType")?,
            PREDICATE_TYPE,
        )?;
        let subjects = statement
            .get("subject")
            .and_then(serde_json::Value::as_array)
            .ok_or("the statement has no subject")?;
        let [subject] = subjects.as_slice() else {
            return Err("the statement must name exactly one subject".into());
        };
        same(
            "the subject name",
            text(subject, "name")?,
            &expect.subject_name,
        )?;
        let digest = subject
            .get("digest")
            .and_then(|d| d.get("sha256"))
            .and_then(serde_json::Value::as_str)
            .ok_or("the subject has no sha256")?;
        same("the subject digest", digest, &expect.sha256)?;
        let cert = result
            .get("signature")
            .and_then(|s| s.get("certificate"))
            .ok_or("an attestation has no certificate")?;
        same("the OIDC issuer", text(cert, "issuer")?, OIDC_ISSUER)?;
        let signer_uri = text(cert, "buildSignerURI")?;
        let prefix = format!("https://{HOSTNAME}/{SIGNER_WORKFLOW}@refs/tags/");
        if !signer_uri.starts_with(&prefix) {
            return Err(format!(
                "the signer {signer_uri:?} is not the release workflow of the tool at a tag"
            ));
        }
        let signer_sha = text(cert, "buildSignerDigest")?;
        if !expect.signer_shas.iter().any(|s| s == signer_sha) {
            return Err(format!(
                "the signer commit {signer_sha} is not a listed release workflow"
            ));
        }
        same(
            "the source ref",
            text(cert, "sourceRepositoryRef")?,
            &format!("refs/tags/v{}", expect.version),
        )?;
        same(
            "the source commit",
            text(cert, "sourceRepositoryDigest")?,
            &expect.tag_commit,
        )?;
        same(
            "the source repo id",
            text(cert, "sourceRepositoryIdentifier")?,
            &expect.repo_id.to_string(),
        )?;
        same(
            "the source repo",
            text(cert, "sourceRepositoryURI")?,
            &format!("https://{HOSTNAME}/{}", expect.repo_slug),
        )?;
        same(
            "the runner",
            text(cert, "runnerEnvironment")?,
            "github-hosted",
        )?;
        let tlog = tlog_time(result)?;
        time = Some(time.map_or(tlog, |t| t.min(tlog)));
        let run = text(cert, "runInvocationURI")?;
        if run.is_empty() || run_uri.as_deref().is_some_and(|r| r != run) {
            return Err("the attestations name no single workflow run".into());
        }
        run_uri = Some(run.to_string());
    }
    match (time, run_uri) {
        (Some(time), Some(run_uri)) => Ok(Checked { time, run_uri }),
        _ => Err("no attestation".into()),
    }
}

/// The attestations of one run: the downloads of e1 (the file that was hashed), the accepted tool releases, and the `gh` to ask.
#[derive(Debug)]
pub struct GhAttestations<'a> {
    gh: Gh,
    downloads: &'a Downloads,
    accepted: Vec<AcceptedWorkflow>,
}

impl<'a> GhAttestations<'a> {
    /// Attestations checked against `accepted` (the list read from origin/main; an empty list accepts nothing).
    #[must_use]
    pub fn new(gh: Gh, downloads: &'a Downloads, accepted: Vec<AcceptedWorkflow>) -> Self {
        Self {
            gh,
            downloads,
            accepted,
        }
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
        version: &str,
        signer_sha: &str,
    ) -> Result<String, String> {
        let file_arg = file.to_str().ok_or("the file path is not UTF-8")?;
        let source_ref = format!("refs/tags/v{version}");
        let command = self.gh.command(&[
            "attestation",
            "verify",
            file_arg,
            "--repo",
            &release.repo.slug,
            "--signer-workflow",
            SIGNER_WORKFLOW,
            "--signer-digest",
            signer_sha,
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
        ]);
        // the cleared environment passes only the token: no GH_HOST, no GH_REPO, nothing that could point `gh` elsewhere
        Self::run(command, "gh attestation verify")
    }

    /// Runs a prepared `gh` command in the cleared environment (only the token, and UTC as the zone: a second guard beside the offset parser) and
    /// returns its stdout; a failure carries a bounded tail of stderr for the run report.
    fn run(mut command: std::process::Command, what: &str) -> Result<String, String> {
        command.env_clear();
        command.env("TZ", "UTC");
        if let Some(token) = std::env::var_os("GH_TOKEN") {
            command.env("GH_TOKEN", token);
        }
        let out = command
            .stdin(Stdio::null())
            .stderr(Stdio::piped())
            .output()
            .map_err(|e| format!("gh could not start: {e}"))?;
        if !out.status.success() {
            let tail = &out.stderr[out.stderr.len().saturating_sub(STDERR_TAIL)..];
            return Err(format!(
                "{what} failed: {}: {}",
                out.status,
                String::from_utf8_lossy(tail).trim()
            ));
        }
        String::from_utf8(out.stdout).map_err(|_| "the output of gh is not UTF-8".into())
    }

    /// The number of attestations the API lists for the digest of the asset: `gh attestation verify` drops attestations that do not match the
    /// policy, so only this list shows a second one of another signer.
    fn listed(&self, release: &Release, sha256: &str) -> Result<usize, String> {
        if !release.repo.slug.starts_with("FreeSynergy-Net/")
            || release.repo.slug.contains(['%', '?', '#', ' '])
        {
            return Err(format!("{:?} is not a repo of our org", release.repo.slug));
        }
        let path = format!(
            "repos/{}/attestations/sha256:{sha256}?per_page={LIST_PAGE}",
            release.repo.slug
        );
        let json = Self::run(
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
        let expect = Expect {
            repo_slug: release.repo.slug.clone(),
            repo_id: release.repo.id,
            version: asset.version.clone(),
            tag_commit: release.tag_commit.clone(),
            subject_name: format!("{}-{}.crate", asset.name, asset.version),
            sha256: downloaded.sha256.clone(),
            signer_shas: self.accepted.iter().map(|a| a.sha.clone()).collect(),
        };
        let mut last = String::from("no listed signer");
        for pair in &self.accepted {
            match self
                .ask(&downloaded.path, release, &asset.version, &pair.sha)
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
    fn verified(&self, release: &Release, asset: &Asset) -> Result<(), String> {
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
        Ok(())
    }
}
