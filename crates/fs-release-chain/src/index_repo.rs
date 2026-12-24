//! Pattern: Adapter (the registry repo `fs-crates` seen through `gh`: allow list, served `.crate` files, the index workflow).

use serde::Deserialize;

use fs_tool_allow_list::{parse_allow, version_of_ref};

use crate::ctx::Ctx;
use crate::frozen_conversion::RegistryIndex;
use crate::gh::{self, Run};
use crate::publishes;
use fs_tool_sys::outcome::Stop;
use fs_tool_sys::owner::same_repo;

/// The registry repo.
pub const INDEX_REPO: &str = "FreeSynergy-Net/fs-crates";
/// The workflow that enters new tags.
pub const INDEX_WORKFLOW: &str = "index.yml";

/// One crate version an index run is expected to enter, as the dry run planned it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    pub krate: String,
    pub version: String,
}

impl Planned {
    /// Reads a line `<crate> <version> cksum <sum> -> crates/<crate>/<file>.crate`; any other line is not a plan line.
    #[must_use]
    pub fn parse(line: &str) -> Option<Planned> {
        let w: Vec<&str> = line.split_whitespace().collect();
        match w.as_slice() {
            [krate, version, "cksum", _, "->", path]
                if *path == format!("crates/{krate}/{krate}-{version}.crate") =>
            {
                Some(Planned {
                    krate: (*krate).to_string(),
                    version: (*version).to_string(),
                })
            }
            _ => None,
        }
    }

    /// The name of the `.crate` file.
    #[must_use]
    pub fn file(&self) -> String {
        format!("{}-{}.crate", self.krate, self.version)
    }
}

fn read(ctx: &Ctx, args: &[&str]) -> Result<fs_tool_sys::sys::Out, Stop> {
    gh::throttle(ctx);
    gh::gh(ctx, args)
}

fn answer<T: for<'a> Deserialize<'a>>(what: &str, text: &str) -> Result<T, Stop> {
    serde_json::from_str(text).map_err(|e| Stop::red(format!("{what}: bad answer ({e})")))
}

/// Whether the tag of this run is one the index takes: the repo has a line in the allow list whose first version is not above
/// it.
///
/// # Errors
/// [`Stop::Red`] when the list cannot be read or parsed (never taken as "not a registry crate"), and when the repo has no line
/// although a manifest at `head` publishes to the registry.
pub fn is_registry_crate(ctx: &Ctx, head: &str) -> Result<bool, Stop> {
    let path = format!("repos/{INDEX_REPO}/contents/allowed-sources.txt");
    let raw = "Accept: application/vnd.github.raw+json";
    let o = read(ctx, &["api", &path, "-H", raw])?;
    if !o.ok() {
        return Err(Stop::red(format!("allow list: {}", o.first_error())));
    }
    let sources = parse_allow(&o.stdout).map_err(|e| Stop::red(format!("allow list: {e:#}")))?;
    let tag = ctx.target.tag();
    let version = version_of_ref(&format!("refs/tags/{tag}"))
        .and_then(|v| Ok(semver::Version::parse(&v)?))
        .map_err(|e| Stop::red(format!("{tag}: {e:#}")))?;
    let ours: Vec<_> = sources
        .iter()
        .filter(|s| same_repo(&s.repo, &ctx.target.slug))
        .collect();
    if ours.is_empty() {
        if let Some(manifest) = publishes::to_registry(ctx, head)? {
            return Err(Stop::red(format!(
                "allow line missing: {manifest} publishes to the registry, {} has no line in allowed-sources.txt of fs-crates",
                ctx.target.slug
            )));
        }
    }
    Ok(ours
        .iter()
        .any(|s| s.from <= version && s.until.as_ref().is_none_or(|u| version <= *u)))
}

/// The note of a repo the index does not take.
#[must_use]
pub fn not_a_crate(ctx: &Ctx) -> String {
    format!(
        "not a registry crate ({} {} has no line in allowed-sources.txt of fs-crates): nothing checked",
        ctx.target.slug,
        ctx.target.tag()
    )
}

#[derive(Deserialize)]
struct Entry {
    name: String,
}

/// The planned versions whose `.crate` file is NOT on `main` of the registry repo.
///
/// # Errors
/// [`Stop::Red`] when GitHub cannot be asked (only "not found" counts as absent).
pub fn missing(ctx: &Ctx, planned: &[Planned]) -> Result<Vec<Planned>, Stop> {
    let mut out = Vec::new();
    for p in planned {
        let path = format!("repos/{INDEX_REPO}/contents/crates/{}?ref=main", p.krate);
        let o = read(ctx, &["api", &path])?;
        if !o.ok() {
            if o.stderr.contains("HTTP 404") {
                out.push(p.clone());
                continue;
            }
            return Err(Stop::red(format!(
                "files of {}: {}",
                p.krate,
                o.first_error()
            )));
        }
        let files: Vec<Entry> = answer("gh api contents", &o.stdout)?;
        if !files.iter().any(|f| f.name == p.file()) {
            out.push(p.clone());
        }
    }
    Ok(out)
}

/// The index runs that are not completed.
///
/// # Errors
/// [`Stop::Red`] when `gh` fails or answers something unexpected.
pub fn in_flight(ctx: &Ctx) -> Result<Vec<Run>, Stop> {
    let fields = "databaseId,workflowName,status,conclusion,headSha,headBranch";
    let o = read(
        ctx,
        &[
            "run",
            "list",
            "--repo",
            INDEX_REPO,
            "--workflow",
            INDEX_WORKFLOW,
            "--limit",
            "30",
            "--json",
            fields,
        ],
    )?;
    if !o.ok() {
        return Err(Stop::red(format!("gh run list: {}", o.first_error())));
    }
    let runs: Vec<Run> = answer("gh run list", &o.stdout)?;
    Ok(runs
        .into_iter()
        .filter(|r| r.status != "completed")
        .collect())
}

/// Starts an index run on `main` and returns its run id.
///
/// # Errors
/// [`Stop::Red`] when `gh` refuses; [`Stop::Halt`] `index-run-unknown` when it names no run.
pub fn dispatch(ctx: &Ctx) -> Result<u64, Stop> {
    let args = [
        "workflow",
        "run",
        INDEX_WORKFLOW,
        "--repo",
        INDEX_REPO,
        "--ref",
        "main",
    ];
    let o = read(ctx, &args)?;
    if !o.ok() {
        return Err(Stop::red(format!("gh workflow run: {}", o.first_error())));
    }
    o.stdout
        .split_whitespace()
        .filter_map(|w| w.rsplit_once("/actions/runs/"))
        .find_map(|(_, id)| id.parse().ok())
        .ok_or_else(|| {
            Stop::halt(
                "index-run-unknown",
                format!(
                    "a look at the runs of {INDEX_REPO} (dispatched, no run named); then run again"
                ),
            )
        })
}

/// State of one run.
#[derive(Deserialize)]
pub struct State {
    pub status: String,
    pub conclusion: Option<String>,
}

/// The state of the index run `id`.
///
/// # Errors
/// [`Stop::Red`] when `gh` fails or answers something unexpected.
pub fn state(ctx: &Ctx, id: u64) -> Result<State, Stop> {
    let path = format!("repos/{INDEX_REPO}/actions/runs/{id}");
    let o = read(ctx, &["api", &path])?;
    if !o.ok() {
        return Err(Stop::red(format!("index run {id}: {}", o.first_error())));
    }
    answer("gh api run", &o.stdout)
}

/// The checksum the registry index holds for a crate version, read through `gh` from `main` of the registry repo (the sparse layout of
/// the index generator). Only a conversion head of a frozen repo asks.
pub struct GhIndex<'a>(
    pub &'a Ctx<'a>,
    pub std::cell::RefCell<std::collections::HashMap<String, Option<String>>>,
);

impl<'a> GhIndex<'a> {
    /// The reader of the registry index of this run.
    #[must_use]
    pub fn new(ctx: &'a Ctx<'a>) -> Self {
        Self(ctx, std::cell::RefCell::default())
    }
}

impl RegistryIndex for GhIndex<'_> {
    fn checksum(&self, name: &str, version: &str) -> Result<Option<String>, String> {
        if !fs_tool_index_generator::valid_name(name) {
            return Err(format!("{name}: not a crate name"));
        }
        // One read per crate name (the lock of a conversion names one version of a crate, often several of one name), and NO run-poll
        // throttle: that sleeps the poll time between queries and is meant for run lists, not for files (it made a conversion head
        // of 40 packages wait for minutes without a word).
        let rows = {
            let mut cache = self.1.borrow_mut();
            if !cache.contains_key(name) {
                let path = format!(
                    "repos/{INDEX_REPO}/contents/{}?ref=main",
                    fs_tool_index_generator::path_of(name)
                );
                let raw = "Accept: application/vnd.github.raw+json";
                let o = gh::gh(self.0, &["api", &path, "-H", raw])
                    .map_err(|e| format!("index of {name}: {e:?}"))?;
                let text = if o.ok() {
                    Some(o.stdout)
                } else if o.stderr.contains("HTTP 404") {
                    None
                } else {
                    return Err(format!("index of {name}: {}", o.first_error()));
                };
                cache.insert(name.to_string(), text);
            }
            cache[name].clone()
        };
        let Some(rows) = rows else { return Ok(None) };
        for line in rows.lines().filter(|l| !l.trim().is_empty()) {
            let row: serde_json::Value =
                serde_json::from_str(line).map_err(|e| format!("index of {name}: {e}"))?;
            if row.get("vers").and_then(|v| v.as_str()) == Some(version) {
                return Ok(row
                    .get("cksum")
                    .and_then(|c| c.as_str())
                    .map(str::to_string));
            }
        }
        Ok(None)
    }
}
