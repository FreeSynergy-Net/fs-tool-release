//! Pattern: Specification – one fact, three places: the release version (`--version`, tag `v<version>`) is the version in
//! `Cargo.toml`, in the `Cargo.lock` entry of that crate (where a lock is committed) and in the first `CHANGELOG.md` heading.
//! A data-mode module repo (no `Cargo.toml`, a `metainfo.xml`) has the version in its first `<release version="...">` element instead
//! of Cargo.toml and Cargo.lock; it must equal the tag and the first CHANGELOG heading too.
//! A scaffold-only program repo (no `Cargo.toml`, no root `metainfo.xml`, a `scaffold.toml`) has the version in `[program] version`
//! of `scaffold.toml`; it must equal the tag and the first CHANGELOG heading too.
//! Everything is read from the checked commit, never from the working tree.

use crate::git::{self, short};
use crate::meta::{Meta, Reach, Risk};
use crate::steps::{Frame, Step};
use fs_tool_sys::outcome::{Note, StepResult, Stop};

/// Version of the crate = tag without `v`.
pub struct Version;

/// The file at the commit, or `None` when it is not there.
fn at(f: &Frame, path: &str) -> Result<Option<String>, Stop> {
    let t = &f.ctx.target;
    let o = git::raw(f.ctx, &t.repo_dir, &["show", &format!("{}:{path}", f.head)])?;
    Ok(o.ok().then_some(o.stdout))
}

/// `(name, version)` of the root crate of a `Cargo.toml`; `version.workspace = true` takes `[workspace.package]`.
fn root_crate(text: &str) -> Result<(Option<String>, String), String> {
    let doc: toml::Table = text.parse().map_err(|e| format!("Cargo.toml: {e}"))?;
    let pkg = doc.get("package").and_then(toml::Value::as_table);
    let ws = doc
        .get("workspace")
        .and_then(|w| w.get("package"))
        .and_then(|p| p.get("version"))
        .and_then(toml::Value::as_str);
    let own = pkg
        .and_then(|p| p.get("version"))
        .and_then(toml::Value::as_str);
    let name = pkg
        .and_then(|p| p.get("name"))
        .and_then(toml::Value::as_str);
    own.or(ws)
        .map(|v| (name.map(str::to_string), v.to_string()))
        .ok_or_else(|| {
            "Cargo.toml has no [package] version and no [workspace.package] version".into()
        })
}

/// The version in the first `## ` heading of a changelog (`## [0.0.9] - date`, `## v0.0.9`, `## 0.0.9`). A `## Unreleased` heading on top (Keep a Changelog) is skipped
/// when it is EMPTY (no line up to the next heading); one that still holds lines is an error, never skipped silently.
fn first_heading(text: &str) -> Result<Option<String>, String> {
    let mut lines = text.lines();
    while let Some(h) = lines.by_ref().find_map(|l| l.strip_prefix("## ")) {
        let h = h.trim_start_matches('[').trim_start_matches('v');
        let word = h
            .split(|c: char| c.is_whitespace() || c == ']')
            .next()
            .unwrap_or("");
        if !word.eq_ignore_ascii_case("unreleased") {
            return Ok(Some(word.to_string()));
        }
        let mut rest = lines.clone().take_while(|l| !l.starts_with("## "));
        if rest.any(|l| !l.trim().is_empty()) {
            return Err("the `## Unreleased` heading on top still holds lines: move them under the heading of the release (or empty it) before the tag".to_string());
        }
    }
    Ok(None)
}

/// The version of `name` in a `Cargo.lock`. A workspace member has no `source` key; a registry copy of the same name (needed by a neighbour that asks an older
/// version) has one and may sort first, so the entry WITHOUT `source` wins and the first entry is the fallback.
fn lock_version(text: &str, name: &str) -> Option<String> {
    let doc: toml::Table = text.parse().ok()?;
    let pkgs = doc.get("package")?.as_array()?;
    let version_of = |own_only: bool| {
        pkgs.iter().find_map(|p| {
            (p.get("name")?.as_str()? == name && (!own_only || p.get("source").is_none()))
                .then(|| p.get("version")?.as_str().map(str::to_string))
                .flatten()
        })
    };
    version_of(true).or_else(|| version_of(false))
}

impl Step for Version {
    fn meta(&self) -> Meta {
        Meta {
            name: "version",
            risk: Risk::View,
            reach: Reach::Local,
            preview: "It is checked that the version in Cargo.toml, Cargo.lock and the CHANGELOG heading of {{sha}} is {{version}}, the tag without v.",
            undo: "none",
        }
    }

    fn run(&self, f: &Frame) -> StepResult {
        let want = &f.ctx.target.version;
        if want.is_empty() || want.starts_with('v') {
            return Err(Stop::red(format!(
                "version: {want:?} is not a version without v"
            )));
        }
        let red = |m: String| Stop::red(format!("version: {m}"));
        // a per-crate release (`--crate`): the manifest and the CHANGELOG are THAT crate's (found by exact name in the checked commit), never the root's
        let (cargo_path, log_path) = match &f.ctx.target.krate {
            Some(k) => crate_files(f, k)?,
            None => ("Cargo.toml".to_string(), "CHANGELOG.md".to_string()),
        };
        let Some(cargo) = at(f, &cargo_path)? else {
            // a data-mode module has no Cargo at all: its version is in metainfo.xml (only without `--crate`)
            if f.ctx.target.krate.is_none() {
                if let Some(meta) = at(f, "metainfo.xml")? {
                    return data_mode(f, want, &meta, &log_path);
                }
                if let Some(scaffold) = at(f, "scaffold.toml")? {
                    return program_mode(f, want, &scaffold, &log_path);
                }
            }
            return Err(red(format!("no {cargo_path} at {}", short(f.head))));
        };
        let (name, have) = root_crate(&cargo).map_err(red)?;
        if let Some(k) = f
            .ctx
            .target
            .krate
            .as_deref()
            .filter(|k| Some(*k) != name.as_deref())
        {
            return Err(red(format!(
                "{cargo_path} is the package {}, not {k}",
                name.as_deref().unwrap_or("?")
            )));
        }
        if &have != want {
            return Err(red(format!("Cargo.toml says {have}, the tag is v{want}")));
        }
        if let (Some(lock), Some(n)) = (at(f, "Cargo.lock")?, name.as_deref()) {
            let l = lock_version(&lock, n);
            if l.as_deref() != Some(want.as_str()) {
                return Err(red(format!(
                    "Cargo.lock has {n} {}, the tag is v{want}",
                    l.as_deref().unwrap_or("not at all")
                )));
            }
        }
        check_log(f, &log_path, want)?;
        Ok(Note::text(format!(
            "version {want} = tag v{want} at {}",
            short(f.head)
        )))
    }
}

/// The first `CHANGELOG` heading is the tag's version (when there is a changelog).
fn check_log(f: &Frame, log_path: &str, want: &str) -> Result<(), Stop> {
    if let Some(log) = at(f, log_path)? {
        let h = first_heading(&log).map_err(|m| Stop::red(format!("version: {m}")))?;
        if h.as_deref() != Some(want) {
            return Err(Stop::red(format!(
                "version: first CHANGELOG heading is {}, the tag is v{want}",
                h.as_deref().unwrap_or("missing")
            )));
        }
        super::changelog_link::check(&log, want).map_err(|m| Stop::red(format!("version: {m}")))?;
    }
    Ok(())
}

/// The version of the first `<release version="...">` of an `AppStream` `metainfo.xml` (the newest release is listed first).
fn first_release(text: &str) -> Option<String> {
    let at = text.find("<release ")?;
    let rest = &text[at..text[at..].find('>').map_or(text.len(), |e| at + e)];
    let v = rest.find("version=\"")? + "version=\"".len();
    let end = rest[v..].find('"')?;
    Some(rest[v..v + end].to_string())
}

/// The data-mode branch: metainfo.xml says the version, the first CHANGELOG heading says it too.
fn data_mode(f: &Frame, want: &str, meta: &str, log_path: &str) -> StepResult {
    let red = |m: String| Stop::red(format!("version: {m}"));
    let have = first_release(meta)
        .ok_or_else(|| red("metainfo.xml has no <release version=\"...\">".into()))?;
    if have != want {
        return Err(red(format!("metainfo.xml says {have}, the tag is v{want}")));
    }
    check_log(f, log_path, want)?;
    Ok(Note::text(format!(
        "version {want} = tag v{want} at {} (data mode: metainfo.xml, no Cargo)",
        short(f.head)
    )))
}

/// `[program] version` of a `scaffold.toml`.
fn program_version(text: &str) -> Result<String, String> {
    let doc: toml::Table = text.parse().map_err(|e| format!("scaffold.toml: {e}"))?;
    doc.get("program")
        .and_then(|p| p.get("version"))
        .and_then(toml::Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| "scaffold.toml has no [program] version".to_string())
}

/// The program mode: `[program] version` of scaffold.toml says the version, the first CHANGELOG heading says it too.
fn program_mode(f: &Frame, want: &str, scaffold: &str, log_path: &str) -> StepResult {
    let red = |m: String| Stop::red(format!("version: {m}"));
    let have = program_version(scaffold).map_err(red)?;
    if have != want {
        return Err(red(format!(
            "scaffold.toml says {have}, the tag is v{want}"
        )));
    }
    check_log(f, log_path, want)?;
    Ok(Note::text(format!(
        "version {want} = tag v{want} at {} (program mode: scaffold.toml, no Cargo)",
        short(f.head)
    )))
}

/// The manifest and the CHANGELOG of the crate `name` at the checked commit: the `Cargo.toml` whose `[package] name` is EXACTLY `name` (never a prefix) and the `CHANGELOG.md` beside it, else the root one.
fn crate_files(f: &Frame, name: &str) -> Result<(String, String), Stop> {
    let t = &f.ctx.target;
    let list = git::out(
        f.ctx,
        &t.repo_dir,
        &["ls-tree", "-r", "--name-only", f.head],
    )?;
    for path in list
        .lines()
        .filter(|l| *l == "Cargo.toml" || l.ends_with("/Cargo.toml"))
    {
        let Some(text) = at(f, path)? else { continue };
        let Ok(doc) = text.parse::<toml::Table>() else {
            continue;
        };
        let named = doc
            .get("package")
            .and_then(|p| p.get("name"))
            .and_then(toml::Value::as_str);
        if named == Some(name) {
            let dir = path.strip_suffix("Cargo.toml").unwrap_or_default();
            let own = format!("{dir}CHANGELOG.md");
            let log = if at(f, &own)?.is_some() {
                own
            } else {
                "CHANGELOG.md".to_string()
            };
            return Ok((path.to_string(), log));
        }
    }
    Err(Stop::red(format!(
        "version: no package named exactly {name} at {}",
        short(f.head)
    )))
}
