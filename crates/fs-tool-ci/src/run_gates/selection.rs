//! Pattern: Strategy (the crate selection of the test and clippy steps and of the landing-head runs; bridge `affected-crates` = `scripts/affected_crates.py`).

use std::path::Path;

use super::environment::Environment;
use super::facts::Given;
use super::subject::LandSelection;

fn affected(
    environment: &Environment,
    scripts: &Path,
    root: &Path,
    base: &str,
    empty_none: bool,
) -> (Option<i32>, String) {
    let script = scripts.join("affected_crates.py").display().to_string();
    let root_text = root.display().to_string();
    let mut arguments = vec!["-I", script.as_str(), root_text.as_str(), base];
    if empty_none {
        arguments.push("--empty-none");
    }
    let out = environment.capture("python3", &arguments, root);
    (out.code, out.stdout.trim_end_matches('\n').to_string())
}

fn packages(line: &str) -> Option<Vec<String>> {
    line.strip_prefix("PACKAGES ")
        .map(|r| r.split_whitespace().map(str::to_string).collect())
}

pub(super) fn diff_selection(environment: &Environment, given: &Given) -> Vec<String> {
    let whole = vec!["--workspace".to_string()];
    let Some(base) = environment.non_empty("FS_GATES_DIFF_BASE") else {
        return whole;
    };
    let (code, out) = affected(environment, &given.scripts, &given.root, &base, false);
    match packages(&out) {
        Some(names) if code == Some(0) => {
            println!("gates: test NARROWED to the crates changed against {base} and their dependants: {} (clippy uses the same selection; fmt, rules, lock, files stay full)", names.join(" "));
            names
                .iter()
                .flat_map(|n| ["-p".to_string(), n.clone()])
                .collect()
        }
        _ => {
            let why = if out.is_empty() {
                format!("affected_crates.py rc={}", code.unwrap_or(127))
            } else {
                out
            };
            println!("gates: test runs the WHOLE workspace ({why})");
            whole
        }
    }
}

pub(super) fn land_selection(
    environment: &Environment,
    given: &Given,
    profiles: &str,
) -> LandSelection {
    let base = environment.value("FS_GATES_LAND_BASE").unwrap_or_default();
    let usable = base.len() == 40
        && base
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        && !base.bytes().all(|b| b == b'0');
    if !usable {
        let head: String = base.chars().take(12).collect();
        println!("gates: landing-head test runs ({profiles}) on the WHOLE workspace (no usable base commit: '{head}')");
        return LandSelection::Workspace;
    }
    let (code, out) = affected(environment, &given.scripts, &given.root, &base, true);
    if code == Some(0) {
        if let Some(names) = packages(&out) {
            println!("gates: landing-head test runs ({profiles}) NARROWED to the crates changed since {base} and their dependants: {}", names.join(" "));
            return LandSelection::Packages(names);
        }
        if let Some(rest) = out.strip_prefix("NONE ") {
            println!("gates: landing-head test runs ({profiles}) SKIPPED: {rest}");
            return LandSelection::Nothing(format!("no changed crate since {base}"));
        }
    }
    let why = if out.is_empty() {
        format!("affected_crates.py rc={}", code.unwrap_or(127))
    } else {
        out
    };
    println!("gates: landing-head test runs ({profiles}) on the WHOLE workspace ({why})");
    LandSelection::Workspace
}

/// The rule of a landing profile name: `^[a-z][a-z0-9_-]{0,31}$`.
#[must_use]
pub fn profile_name_ok(p: &str) -> bool {
    let mut bytes = p.bytes();
    p.len() <= 32
        && bytes.next().is_some_and(|b| b.is_ascii_lowercase())
        && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}
