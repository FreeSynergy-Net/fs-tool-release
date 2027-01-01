//! Pattern: Template Method (the end of one gate run, as gates.sh: end snapshot, guard step, findings list, `gates-finding:` lines, timing table, evidence block, audit block, rc).

use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};

use super::environment::{Captured, Environment};
use super::guard;
use super::plan::{audit_not_run, guard_step};
use super::report::{finding_lines, findings_text, safe_branch, timing_table};
use super::runner::{Collected, Runner};
use super::session::scratch_base;
use super::subject::Subject;

fn append(path: &Path, text: &str) {
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(text.as_bytes());
    }
}

fn summary(environment: &Environment, text: &str) {
    if let Some(path) = environment.non_empty("GITHUB_STEP_SUMMARY") {
        append(Path::new(&path), text);
    }
}

/// A report bridge: `bash -c '. <library>; <function> "$@"'` with its output captured.
fn report_bridge(
    environment: &Environment,
    subject: &Subject,
    body: &str,
    arguments: &[String],
) -> Captured {
    let library = subject.script("lib_gates_list.sh").display().to_string();
    let mut all: Vec<&str> = vec!["-c", body, &library];
    all.extend(arguments.iter().map(String::as_str));
    environment.capture("bash", &all, &subject.root)
}

/// The folder of the findings list: `FS_GATES_FINDINGS_DIR`, else `RUNNER_TEMP`/`TMPDIR` in CI, else the scratch folder; never inside the checkout.
fn findings_folder(environment: &Environment, root: &Path) -> PathBuf {
    let folder = environment
        .non_empty("FS_GATES_FINDINGS_DIR")
        .unwrap_or_else(|| {
            if environment.non_empty("CI").is_some() {
                environment
                    .non_empty("RUNNER_TEMP")
                    .or_else(|| environment.non_empty("TMPDIR"))
                    .unwrap_or_else(|| std::env::temp_dir().display().to_string())
            } else {
                scratch_base(environment)
            }
        });
    let folder = PathBuf::from(folder);
    let _ = fs::create_dir_all(&folder);
    let real = fs::canonicalize(&folder).unwrap_or_else(|_| folder.clone());
    if real.starts_with(fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf())) {
        return environment
            .non_empty("TMPDIR")
            .map_or_else(std::env::temp_dir, PathBuf::from);
    }
    folder
}

fn git_line(environment: &Environment, root: &Path, arguments: &[&str]) -> String {
    let out = environment.capture("git", arguments, root);
    if out.ok() {
        out.stdout.trim().to_string()
    } else {
        String::new()
    }
}

/// The branch name for the findings file and the short head (`HEAD` detached: the short head; unknown: `unknown`).
fn branch_and_head(environment: &Environment, root: &Path) -> (String, String) {
    let short = git_line(environment, root, &["rev-parse", "--short", "HEAD"]);
    let branch = git_line(environment, root, &["rev-parse", "--abbrev-ref", "HEAD"]);
    let branch = match branch.as_str() {
        "" => "unknown".to_string(),
        "HEAD" if short.is_empty() => "unknown".to_string(),
        "HEAD" => short.clone(),
        _ => branch,
    };
    let head = if short.is_empty() {
        "?".to_string()
    } else {
        short
    };
    (branch, head)
}

/// The evidence block (bridge `evidence`: `gates_beleg` of `lib_gates_list.sh`), printed and appended to the findings list.
fn evidence_block(
    environment: &Environment,
    subject: &Subject,
    collected: &Collected,
    rustc: &str,
    file: &Path,
) {
    let mut evidence = vec![
        subject.root_text(),
        environment.value("RUSTUP_TOOLCHAIN").unwrap_or_default(),
        rustc.to_string(),
        if subject.flags.like_ci {
            "1".into()
        } else {
            String::new()
        },
    ];
    evidence.extend(
        collected
            .records
            .iter()
            .map(|r| format!("{}={}", r.name, r.rc)),
    );
    let mut with_mode = environment.clone();
    with_mode.set("no_test", if subject.flags.no_test { "1" } else { "" });
    let block = report_bridge(
        &with_mode,
        subject,
        "set -uo pipefail; . \"$0\"; gates_beleg \"$@\"",
        &evidence,
    );
    print!("{}{}", block.stdout, block.stderr);
    append(file, &block.stdout);
}

/// The audit block of `--audit` (bridge `audit-block`: `gates_inspection_block`, the findings and the not-run list as the two arrays it reads); the count of its flaws.
fn audit_block(
    environment: &Environment,
    subject: &Subject,
    collected: &Collected,
    file: &Path,
) -> usize {
    let mut arguments = vec![collected.findings.len().to_string()];
    arguments.extend(collected.findings.iter().cloned());
    arguments.extend(audit_not_run(subject));
    let body = "set -uo pipefail; src=$0; n=$1; shift; findings=(\"${@:1:n}\"); inspection_notrun=(\"${@:n+1}\"); . \"$src\"; gates_inspection_block";
    let block = report_bridge(environment, subject, body, &arguments);
    print!("{}", block.stdout);
    append(file, &block.stdout);
    summary(environment, &block.stdout);
    // `  - stage=` is the line literal the bridged shell function prints per flaw
    let mut flaws = block
        .stdout
        .lines()
        .filter(|l| l.starts_with("  - stage="))
        .count();
    if block.code != Some(0) {
        eprintln!("gates FAILED: the audit block could not be made (bridge audit-block)");
        flaws += 1;
    }
    flaws
}

/// Runs the end of the run and returns the exit code of the whole run.
pub(super) fn finish(runner: &mut Runner<'_>, subject: &Subject, rustc: &str) -> i32 {
    let environment = runner.execution.environment;
    if let Err(text) = guard::snapshot(
        environment,
        &subject.scripts,
        &subject.root,
        &subject.snapshot_end,
    ) {
        eprintln!("{text}");
    }
    runner.one(&guard_step(), subject);
    let collected = runner.collected.clone();
    let root = subject.root.as_path();
    let (branch, head) = branch_and_head(environment, root);
    let run = environment
        .non_empty("FS_GATES_RUN")
        .map_or_else(String::new, |r| format!("-{r}"));
    let file = findings_folder(environment, root)
        .join(format!("findings-{}{run}.md", safe_branch(&branch)));
    let work = runner.work.to_path_buf();
    let output_of =
        move |name: &str| fs::read_to_string(work.join(format!("{name}.out"))).unwrap_or_default();
    let text = findings_text(&branch, &head, &collected, &output_of, subject.library);
    if fs::write(&file, &text).is_err() {
        eprintln!("gates: warning: could not write {}", file.display());
    }
    summary(environment, &text);
    for line in finding_lines(&collected) {
        println!("{line}");
    }
    let table = timing_table(&collected.records);
    print!("{table}");
    summary(environment, &table);
    evidence_block(environment, subject, &collected, rustc, &file);
    let audit_flaws = if subject.flags.full_audit {
        audit_block(environment, subject, &collected, &file)
    } else {
        0
    };
    if !collected.findings.is_empty() || audit_flaws != 0 {
        let names: Vec<&str> = collected
            .findings
            .iter()
            .filter_map(|f| f.split('|').next())
            .collect();
        eprintln!(
            "gates FAILED: {} step(s) red: {} (audit flaws: {audit_flaws}; list: {})",
            collected.findings.len(),
            names.join(" "),
            file.display()
        );
        return 1;
    }
    println!("gates ok: {} at {head}", subject.root.display());
    0
}
