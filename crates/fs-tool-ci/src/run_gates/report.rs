//! Pattern: Builder (the texts at the end of a run: the findings list, the `gates-finding:` lines, the timing table; pure functions over what the walk collected).

use std::fmt::Write as _;

use super::runner::{Collected, StepRecord};
use super::subject::CLIPPY_TAIL;

/// One `gates-finding:` line per finding (read by gates-complete and the shadow diff).
#[must_use]
pub fn finding_lines(collected: &Collected) -> Vec<String> {
    collected
        .findings
        .iter()
        .map(|f| format!("gates-finding: {f}"))
        .collect()
}

/// The timing table of every step that ran (seconds with one decimal, the nextest share, the sum of the rounded seconds).
#[must_use]
pub fn timing_table(records: &[StepRecord]) -> String {
    let mut text = String::from(
        "### Gates: step | seconds\n\n| Step | Seconds | of which nextest run |\n|---|---:|---:|\n",
    );
    let mut total = 0.0;
    for r in records {
        let seconds = format!("{:.1}", r.seconds);
        total += seconds.parse::<f64>().unwrap_or(0.0);
        let nextest = r
            .nextest_seconds
            .map_or_else(|| "-".to_string(), |s| format!("{s:.1}"));
        let _ = writeln!(text, "| {} | {seconds} | {nextest} |", r.name);
    }
    let _ = writeln!(text, "| **sum of steps** | {total:.1} | |");
    text
}

/// The branch part of the findings file name: every character outside `A-Za-z0-9._-` becomes `-`.
#[must_use]
pub fn safe_branch(branch: &str) -> String {
    branch
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '-'
            }
        })
        .collect()
}

/// The commands that check one finding again (`{ROOT}`/`{SCRIPTS}` are placeholders, as in gates.sh). Only plain words from the output are used.
#[must_use]
pub fn check_again(name: &str, output: &str, library: bool) -> Vec<String> {
    let tail = CLIPPY_TAIL.join(" ");
    let script = |file: &str| vec![format!("bash {{SCRIPTS}}/{file} {{ROOT}}")];
    let plain = |w: &str| {
        !w.is_empty()
            && w.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    };
    let lines = match name {
        "fmt" => vec!["cargo fmt --check".to_string()],
        "clippy" => {
            let mut crates: Vec<&str> = output
                .split("--> crates/")
                .skip(1)
                .filter_map(|rest| rest.split('/').next())
                .filter(|w| plain(w))
                .collect();
            crates.sort_unstable();
            crates.dedup();
            let selection = crates.iter().fold(String::new(), |mut all, c| {
                let _ = write!(all, " -p {c}");
                all
            });
            vec![format!(
                "cargo clippy{selection} --all-targets --all-features --locked -- {tail}"
            )]
        }
        "test" | "doctest" => test_again(output),
        _ if name.starts_with("test-") => test_again(output),
        "rust-rules" => vec!["python3 -I {SCRIPTS}/check_rust_rules.py {ROOT}".to_string()],
        "lock" => script("gates-lock.sh"),
        "sources" => script("sources-gate.sh"),
        "package-line" => script("package-line.sh"),
        "files" => script("gates-files.sh"),
        "licence" => script("licence-gate.sh"),
        "doors" => script("doors-gate.sh"),
        "commands" => script("commands-gate.sh"),
        "bin-build" => script("bin-build-gate.sh"),
        "identity" => vec!["bash {SCRIPTS}/identity-check {ROOT}".to_string()],
        _ => Vec::new(),
    };
    if library {
        lines
            .into_iter()
            .map(|l| l.replace(" --locked", ""))
            .collect()
    } else {
        lines
    }
}

/// The rerun commands cargo names (the line `error: test failed, to rerun pass` with `-p X --lib`); else the whole workspace.
fn test_again(output: &str) -> Vec<String> {
    let mut lines: Vec<String> = output
        .lines()
        .filter_map(|l| l.strip_prefix("error: test failed, to rerun pass `"))
        .filter_map(|rest| rest.strip_suffix('`'))
        .filter(|spec| {
            spec.starts_with("-p ")
                && spec
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b" _-".contains(&b))
        })
        .map(|spec| format!("cargo test {spec} --all-features --locked"))
        .collect();
    lines.dedup();
    if lines.is_empty() {
        lines.push("cargo test --workspace --all-features --locked --no-fail-fast".into());
    }
    lines
}

/// The first six lines of an output that look like an error, joined with ` // `.
#[must_use]
pub fn first_error_lines(output: &str) -> String {
    output
        .lines()
        .filter(|l| {
            ["error", "FAILED", "panicked", "Diff in", "gates FAILED"]
                .iter()
                .any(|w| l.contains(w))
                || l.starts_with("warning")
        })
        .take(6)
        .collect::<Vec<_>>()
        .join(" // ")
}

/// The findings list (Markdown checklist): header, the count line, one item per finding with its check-again commands and first error lines.
#[must_use]
pub fn findings_text(
    branch: &str,
    short_head: &str,
    collected: &Collected,
    output_of: &dyn Fn(&str) -> String,
    library: bool,
) -> String {
    let total = collected.records.len();
    let red = collected.findings.len();
    let mut text = format!(
        "# Findings {branch} ({short_head})\n\n{red} findings, {} of {total} steps green (steps and rcs: see the gates-evidence lines).\n",
        total.saturating_sub(red)
    );
    for finding in &collected.findings {
        let mut parts = finding.splitn(4, '|');
        let (name, severity, rc, command) = (
            parts.next().unwrap_or_default(),
            parts.next().unwrap_or_default(),
            parts.next().unwrap_or_default(),
            parts.next().unwrap_or_default(),
        );
        let output = output_of(name);
        let _ = write!(
            text,
            "\n- [ ] **{name}** (severity {severity}, rc {rc}): `{command}`\n"
        );
        let again = check_again(name, &output, library);
        if again.is_empty() {
            text.push_str("  - check again: (none: only the full run checks this)\n");
        }
        for line in again {
            let _ = writeln!(text, "  - check again: {line}");
        }
        let _ = writeln!(
            text,
            "  - first error lines: {}",
            first_error_lines(&output)
        );
    }
    text
}
