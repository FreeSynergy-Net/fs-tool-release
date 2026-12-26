//! Test support for the workflow files in `workflows/`: the list of files, reading, step bodies, and mutated copies.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::{have_yaml, python};

pub const FILES: [&str; 88] = [
    "address-change",
    "adr-write",
    "agent-run",
    "base-version",
    "branch-rewrite",
    "branches-cleanup",
    "branches-propose",
    "breaking-wave",
    "bugfix",
    "build",
    "build-library",
    "build-module",
    "build-program",
    "catalog",
    "catalog-bump",
    "checklist-tick",
    "cleanup-targets",
    "components-build",
    "coordination-round",
    "coordinator-round",
    "cost-reconcile",
    "cut",
    "decision",
    "docs-cleanup",
    "docs-follow",
    "dossier",
    "download-readonly",
    "exception-talk",
    "fault-diagnosis",
    "feature-list",
    "ff-and-tag",
    "form-new",
    "frontend-describe",
    "frontend-rebuild",
    "frontend-round",
    "handoff-update",
    "handover",
    "handover-announce",
    "handover-read-context",
    "handover-restart",
    "handover-state-line",
    "handover-write-handover",
    "icon-round",
    "kit-new",
    "lib-move",
    "library-package",
    "library-version",
    "lift",
    "lift-v1plus",
    "module-check",
    "module-extend",
    "module-new",
    "people-intake",
    "picture-acceptance",
    "pin-cascade",
    "pipelines",
    "program-new",
    "program-scaffold-base",
    "program-sheet",
    "provider-reinstall",
    "publish-doc",
    "release-environment-check",
    "release-flow",
    "rename",
    "rename-by-module",
    "report-to-strategy",
    "repos-sync",
    "research",
    "resources-repo",
    "restart-handoff",
    "review",
    "scaffold-expand",
    "scaffold-extract",
    "scaffold-version-lift",
    "search-replace",
    "server-setup",
    "slot-check",
    "standalone-build",
    "style-new",
    "test-run",
    "trait-delta",
    "upstream-request",
    "upstream-update",
    "upstream-watch",
    "user-decision",
    "wip-continue",
    "workflow-maintenance",
    "wrapper-integration",
];

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn script() -> PathBuf {
    root().join("scripts/check_workflows.py")
}

/// The hidden alias table of the English-names bundle (`data/workflow-aliases.tsv`, old name -> new name; removable after one release).
pub fn alias_of(name: &str) -> Option<String> {
    let table = fs::read_to_string(root().join("data/workflow-aliases.tsv")).unwrap_or_default();
    table
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once('\t'))
        .find(|(old, _)| *old == name)
        .map(|(_, new)| new.to_string())
}

/// Reads a workflow by its name; an old (German) name is looked up through the alias table.
pub fn read(name: &str) -> String {
    let name = alias_of(name).unwrap_or_else(|| name.to_string());
    let dir = root().join("workflows");
    let toml_file = dir.join(format!("{name}.toml"));
    if toml_file.is_file() {
        // the test view (never shipped; deleted with the last caller): the structural TOML as the old YAML-style text
        return super::flow_view::view_text(&fs::read_to_string(toml_file).unwrap());
    }
    fs::read_to_string(dir.join(format!("{name}.yaml"))).unwrap()
}

/// The flow `name` in a temp folder: the structural TOML of the (edited) text, or the text itself when it cannot be converted.
fn write_flow(dir: &Path, name: &str, text: &str) {
    match super::flow_view::to_toml(text) {
        Some(t) => fs::write(dir.join(format!("{name}.toml")), t).unwrap(),
        None => fs::write(dir.join(format!("{name}.yaml")), text).unwrap(),
    }
}

/// The step names of a file (`  - name:` lines of the `do` list; the files keep that layout).
pub fn step_names(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| l.strip_prefix("  - ")?.strip_suffix(':'))
        .map(str::to_string)
        .collect()
}

/// The text of one step of a file (from its `  - name:` line to the next step).
pub fn step_body(text: &str, step: &str) -> String {
    let body = text.split(&format!("\n  - {step}:\n")).nth(1).unwrap();
    // the body keeps the line break before its first line, so a key that comes first (`then: end`) is found like any other
    format!("\n{}", body.split("\n  - ").next().unwrap())
}

/// The run rule set `workflows/run/rules.toml` (the ONE place of the states of a run).
pub fn rules() -> String {
    fs::read_to_string(root().join("workflows/run/rules.toml")).unwrap()
}

/// A copy of `workflows/` in a temp folder with `file` changed by `edit` and the rule set changed by `edit_rules`; returns exit code and
/// output of the check.
pub fn mutated_both(
    file: &str,
    edit: impl Fn(String) -> String,
    edit_rules: impl Fn(String) -> String,
) -> (i32, String) {
    let tmp = tempfile::tempdir().unwrap();
    for f in FILES {
        let text = read(f);
        let text = if f == file { edit(text) } else { text };
        write_flow(tmp.path(), f, &text);
    }
    fs::create_dir(tmp.path().join("run")).unwrap();
    fs::write(tmp.path().join("run/rules.toml"), edit_rules(rules())).unwrap();
    python(&script(), &[tmp.path()])
}

/// A copy of `workflows/` in a temp folder with `file` changed by `edit`; returns exit code and output of the check.
pub fn mutated(file: &str, edit: impl Fn(String) -> String) -> (i32, String) {
    mutated_both(file, edit, |r| r)
}

/// The rule set changed by `edit`, the flows as they are.
pub fn assert_rules_red(needle: &str, edit: impl Fn(String) -> String) {
    let (code, out) = mutated_both("", |t| t, edit);
    check_red(code, &out, needle);
}

/// The flows as they are, in a folder without a rule set file; returns exit code and output of the check with the real script.
pub fn run_without_own_rules() -> (i32, String) {
    let tmp = tempfile::tempdir().unwrap();
    for f in FILES {
        write_flow(tmp.path(), f, &read(f));
    }
    python(&script(), &[tmp.path()])
}

/// The flows as they are, no rule set in the folder AND none beside the script (a copy of the two scripts in a tree without `workflows/`).
pub fn assert_red_without_any_rules(needle: &str) {
    let tool = tempfile::tempdir().unwrap();
    fs::create_dir(tool.path().join("scripts")).unwrap();
    for f in ["check_workflows.py", "check_run_rules.py"] {
        fs::copy(
            root().join("scripts").join(f),
            tool.path().join("scripts").join(f),
        )
        .unwrap();
    }
    let tmp = tempfile::tempdir().unwrap();
    for f in FILES {
        write_flow(tmp.path(), f, &read(f));
    }
    let (code, out) = python(
        &tool.path().join("scripts/check_workflows.py"),
        &[tmp.path()],
    );
    check_red(code, &out, needle);
}

/// One state of a run checked against the real rule set (`check_run_rules.py <rules> <state> [reason]`).
pub fn run_state(state: &str, reason: Option<&str>) -> (i32, String) {
    let rules = root().join("workflows/run/rules.toml");
    let state = PathBuf::from(state);
    let reason = reason.map(PathBuf::from);
    let mut args: Vec<&Path> = vec![&rules, &state];
    if let Some(r) = &reason {
        args.push(r);
    }
    python(&root().join("scripts/check_run_rules.py"), &args)
}

/// A change that must stay green (a valid use of the profile).
pub fn assert_green(file: &str, edit: impl Fn(String) -> String) {
    let (code, out) = mutated(file, edit);
    assert_eq!(code, if have_yaml() { 0 } else { 2 }, "{out}");
}

fn check_red(code: i32, out: &str, needle: &str) {
    if have_yaml() {
        assert_eq!(code, 1, "{out}");
        assert!(out.contains(needle), "wanted {needle:?} in:\n{out}");
    } else {
        assert_eq!(code, 2, "{out}");
    }
}

/// A mutation must turn the check red and say `needle`; without `PyYAML` the check says `skipped` (exit 2) instead.
pub fn assert_red(file: &str, needle: &str, edit: impl Fn(String) -> String) {
    let (code, out) = mutated(file, edit);
    check_red(code, &out, needle);
}

pub fn pos(text: &str, step: &str) -> usize {
    step_names(text)
        .iter()
        .position(|n| n == step)
        .unwrap_or_else(|| panic!("no step {step}"))
}

pub fn in_order(text: &str, order: &[&str]) -> bool {
    order.windows(2).all(|w| pos(text, w[0]) < pos(text, w[1]))
}

pub fn run_self_test(name: &str) {
    // no silent skip: without python3 the self test cannot run, and a test that did not run is not green
    assert!(
        Command::new("python3").arg("--version").output().is_ok(),
        "python3 is missing: the self test {name} was NOT run"
    );
    let out = Command::new("bash")
        .arg(root().join("scripts").join(name))
        .output()
        .expect("bash");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success() && text.contains("all ok"),
        "{text}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}
