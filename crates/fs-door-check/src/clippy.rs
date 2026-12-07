//! Runs clippy with the central list and keeps what it says.
//!
//! Pattern: Adapter - the port to `cargo clippy` and its messages.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::{Command, Stdio};

use cargo_metadata::semver::Version;
use cargo_metadata::{Message, Metadata, MetadataCommand, Package};

use crate::list::{CentralList, CANARY};
use crate::Options;

/// Pattern: Value Object - one use of a guarded path.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Use {
    /// File, relative to the workspace root, with `/`.
    pub file: String,
    /// Line.
    pub line: usize,
    /// Column.
    pub column: usize,
    /// The guarded path.
    pub path: String,
    /// Package of the file.
    pub package: String,
}

/// Pattern: Value Object - everything one clippy run said about the central list.
#[derive(Debug, Default)]
pub struct Evidence {
    /// The uses found.
    pub uses: BTreeSet<Use>,
    /// The highest resolved version of every package in the graph.
    pub versions: BTreeMap<String, Version>,
    /// Listed paths that do not resolve.
    pub unresolved: BTreeSet<String>,
    /// Checked packages that did not report the canary (the list did not reach them).
    pub silent: BTreeSet<String>,
}

fn backticked(text: &str) -> Option<&str> {
    text.split('`').nth(1)
}

fn defines(package: &Package, path: &str) -> bool {
    path.split("::").next() == Some(package.name.replace('-', "_").as_str())
}

fn target_kinds(package: &Package) -> (bool, bool) {
    let has = |wanted: &[&str]| {
        package
            .targets
            .iter()
            .any(|t| t.kind.iter().any(|k| wanted.contains(&k.as_str())))
    };
    (
        has(&["lib", "rlib", "dylib", "cdylib", "staticlib", "proc-macro"]),
        has(&["bin"]),
    )
}

pub(crate) fn metadata(options: &Options) -> Result<Metadata, String> {
    let mut command = MetadataCommand::new();
    command.current_dir(&options.root);
    let mut extra = vec!["--all-features".to_owned()];
    if options.locked {
        extra.push("--locked".to_owned());
    }
    command
        .other_options(extra)
        .exec()
        .map_err(|e| format!("cargo metadata: {e}"))
}

/// `cargo clippy` over the chosen targets, with the central list and the two lints forced.
fn clippy_command(options: &Options, libs: bool, bins: bool) -> Result<Command, String> {
    let conf = options
        .conf
        .canonicalize()
        .map_err(|e| format!("{}: {e}", options.conf.display()))?;
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let mut command = Command::new(cargo);
    command.current_dir(&options.root).args([
        "clippy",
        "--all-features",
        "--keep-going",
        "--message-format=json",
    ]);
    if options.packages.is_empty() {
        command.arg("--workspace");
    }
    for package in &options.packages {
        command.args(["-p", package]);
    }
    if libs {
        command.arg("--lib");
    }
    if bins {
        command.arg("--bins");
    }
    if options.locked {
        command.arg("--locked");
    }
    // forced twice: the variable for clippy, `--config` so that an `[env]` table of a config file above the repo cannot replace it
    command.env("CLIPPY_CONF_DIR", &conf);
    command
        .arg("--config")
        .arg(format!("env.CLIPPY_CONF_DIR.value='{}'", conf.display()));
    command.args(["--config", "env.CLIPPY_CONF_DIR.force=true"]);
    command.args([
        "--",
        "--force-warn",
        "clippy::disallowed_methods",
        "--force-warn",
        "clippy::disallowed_fields",
    ]);
    Ok(command)
}

/// Runs clippy over the libraries and binaries; `None` = no guarded crate is in the dependency graph.
///
/// # Errors
/// cargo could not run or failed.
pub fn run(options: &Options, list: &CentralList) -> Result<Option<Evidence>, String> {
    let meta = metadata(options)?;
    let guarded = list.crates();
    if !meta.packages.iter().any(|p| guarded.contains(&p.name)) {
        return Ok(None);
    }
    let selected: Vec<&Package> = meta
        .workspace_packages()
        .into_iter()
        .filter(|p| options.packages.is_empty() || options.packages.contains(&p.name))
        .collect();
    let (libs, bins) = selected
        .iter()
        .map(|p| target_kinds(p))
        .fold((false, false), |a, b| (a.0 || b.0, a.1 || b.1));
    if !libs && !bins {
        return Err("no library or binary target to check".to_owned());
    }
    let mut command = clippy_command(options, libs, bins)?;
    command.stdout(Stdio::piped()).stderr(Stdio::inherit());
    let output = command.output().map_err(|e| format!("cargo clippy: {e}"))?;
    let (mut evidence, reported) = read(&output.stdout, &meta, list)?;
    for package in &meta.packages {
        let highest = evidence
            .versions
            .entry(package.name.clone())
            .or_insert_with(|| package.version.clone());
        if package.version > *highest {
            *highest = package.version.clone();
        }
    }
    if !output.status.success() {
        return Err("cargo clippy failed: the doors were not checked".to_owned());
    }
    evidence.silent = selected
        .iter()
        .filter(|p| {
            let (lib, bin) = target_kinds(p);
            (lib || bin) && !reported.contains(&p.name)
        })
        .map(|p| p.name.clone())
        .collect();
    Ok(Some(evidence))
}

/// Sorts the messages of clippy; the second value: the packages that reported the canary.
fn read(
    stdout: &[u8],
    meta: &Metadata,
    list: &CentralList,
) -> Result<(Evidence, BTreeSet<String>), String> {
    let mut evidence = Evidence::default();
    let mut reported = BTreeSet::new();
    for message in Message::parse_stream(stdout) {
        let Message::CompilerMessage(found) = message.map_err(|e| e.to_string())? else {
            continue;
        };
        let Some(package) = meta.packages.iter().find(|p| p.id == found.package_id) else {
            continue;
        };
        let diagnostic = found.message;
        if diagnostic.message.contains("does not refer to a reachable") {
            match backticked(&diagnostic.message) {
                Some(CANARY) => {
                    reported.insert(package.name.clone());
                }
                // inside the crate that defines a path, clippy cannot resolve it through the re-exports: those uses are NOT checked
                // (the defining crate is the door itself); a typo still shows in every crate that depends on it
                Some(path) if list.paths.contains(path) && !defines(package, path) => {
                    evidence.unresolved.insert(path.to_owned());
                }
                _ => {}
            }
            continue;
        }
        let code = diagnostic.code.as_ref().map(|c| c.code.as_str());
        if !matches!(
            code,
            Some("clippy::disallowed_methods" | "clippy::disallowed_fields")
        ) {
            if matches!(
                diagnostic.level,
                cargo_metadata::diagnostic::DiagnosticLevel::Error
            ) {
                eprintln!("{}", diagnostic.rendered.unwrap_or(diagnostic.message));
            }
            continue;
        }
        let (Some(path), Some(span)) = (
            backticked(&diagnostic.message),
            diagnostic.spans.iter().find(|s| s.is_primary),
        ) else {
            return Err(format!("unreadable clippy message: {}", diagnostic.message));
        };
        // a caller's own list is not read in this run, so every use names a path of the central one
        evidence.uses.insert(Use {
            file: relative(&span.file_name, meta.workspace_root.as_std_path()),
            line: span.line_start,
            column: span.column_start,
            path: path.to_owned(),
            package: package.name.clone(),
        });
    }
    Ok((evidence, reported))
}

fn relative(file: &str, root: &Path) -> String {
    let path = Path::new(file);
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}
