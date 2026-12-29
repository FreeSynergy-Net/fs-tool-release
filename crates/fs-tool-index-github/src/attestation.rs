//! Pattern: Adapter (the attestation of one `.crate` asset behind the trait `Attestations`: `gh attestation verify` does the cryptography, this file
//! pins every flag as a constant and then RE-CHECKS every value in the JSON it printed; the exit code alone is never trusted).

use crate::build_pins::pinned_build;
use crate::signer::{accept_signer, Signer};

/// The only predicate type accepted.
pub const PREDICATE_TYPE: &str = "https://slsa.dev/provenance/v1";
/// The only OIDC issuer accepted.
pub const OIDC_ISSUER: &str = "https://token.actions.githubusercontent.com";
/// The only host accepted.
pub const HOSTNAME: &str = "github.com";

/// The page size of the attestation list (a full page is refused: a second page could hide one).
pub(crate) const LIST_PAGE: usize = 100;

/// What the attestation of one asset must say; every field comes from OUR side (the release object and the streamed digest), never from the JSON.
#[derive(Clone, Debug)]
pub struct Expect {
    /// `Owner/name` of the source repo.
    pub repo_slug: String,
    /// The numeric id of the source repo.
    pub repo_id: u64,
    /// The crate version.
    pub version: String,
    /// The REAL tag name of the release (`v<version>` or `<crate>-v<version>`); the source ref must be exactly `refs/tags/<tag>`.
    pub tag: String,
    /// The commit the tag points to.
    pub tag_commit: String,
    /// `<name>-<version>.crate`.
    pub subject_name: String,
    /// The streamed sha256 of the file.
    pub sha256: String,
    /// The accepted signers: every listed (workflow, sha) pair of `data/accepted-release-workflows.toml`.
    pub signers: Vec<Signer>,
    /// The former slugs of the repo (`data/former-repo-names.toml`, already checked against the live id): a certificate made before the rename names one.
    pub former_slugs: Vec<String>,
    /// The numeric id of the org (the same file): a certificate of a former slug must name it as the owner.
    pub org_id: u64,
}

pub(crate) fn text<'a>(v: &'a serde_json::Value, key: &str) -> Result<&'a str, String> {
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
            .filter(|t| t.bytes().all(|b| b.is_ascii_digit()))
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

/// The workflow run of one certificate: a run of the source repo itself, and the same one as the entries before it.
fn run_of(
    cert: &serde_json::Value,
    repo_slug: &str,
    before: Option<&str>,
) -> Result<String, String> {
    let run = text(cert, "runInvocationURI")?;
    if !run.starts_with(&format!("https://{HOSTNAME}/{repo_slug}/actions/runs/")) {
        return Err(format!("the run {run:?} is not a run of {repo_slug}"));
    }
    if before.is_some_and(|r| r != run) {
        return Err("the attestations name no single workflow run".into());
    }
    Ok(run.to_string())
}

/// What a verified attestation says that the index keeps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checked {
    /// The signed transparency-log time.
    pub time: u64,
    /// The workflow run (`runInvocationURI`, with its attempt) that attested the asset.
    pub run_uri: String,
    /// The commit of the signer workflow (`buildSignerDigest`); every attestation of the asset names the same one.
    pub signer_commit: String,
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
    let mut signer_commit: Option<String> = None;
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
        // A library release attests every crate of the tag in ONE statement: the subject of THIS file is found by its exact name, once; the
        // other subjects are the same release's other crates, each checked by its own entry. A name twice (even with the same digest) is red.
        let mut names = std::collections::BTreeSet::new();
        for other in subjects {
            if !names.insert(text(other, "name")?) {
                return Err("the statement names a subject twice".into());
            }
        }
        let subject = subjects
            .iter()
            .find(|s| text(s, "name").is_ok_and(|n| n == expect.subject_name))
            .ok_or_else(|| {
                format!(
                    "the statement does not name the subject {}",
                    expect.subject_name
                )
            })?;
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
        let signer = text(cert, "buildSignerDigest")?;
        accept_signer(text(cert, "buildSignerURI")?, signer, &expect.signers)?;
        if signer_commit.as_deref().is_some_and(|s| s != signer) {
            return Err("the attestations of one asset name different signer commits".into());
        }
        signer_commit = Some(signer.to_string());
        same(
            "the source ref",
            text(cert, "sourceRepositoryRef")?,
            &format!("refs/tags/{}", expect.tag),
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
        let slug = crate::former_slug::certificate_slug(cert, expect)?;
        same(
            "the runner",
            text(cert, "runnerEnvironment")?,
            "github-hosted",
        )?;
        pinned_build(cert, expect, &slug)?;
        let tlog = tlog_time(result)?;
        time = Some(time.map_or(tlog, |t| t.min(tlog)));
        let run = run_of(cert, &slug, run_uri.as_deref())?;
        run_uri = Some(run);
    }
    match (time, run_uri, signer_commit) {
        (Some(time), Some(run_uri), Some(signer_commit)) => Ok(Checked {
            time,
            run_uri,
            signer_commit,
        }),
        _ => Err("no attestation".into()),
    }
}
