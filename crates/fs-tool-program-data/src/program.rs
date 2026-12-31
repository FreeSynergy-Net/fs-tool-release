//! Pattern: Chain of Responsibility (the checks of a program repo run in order and each one stops the later ones that need its result: the format word, the parse of program.toml, then the descriptions it names, then the files it does not name).

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use fs_format_fsf::parse_frontend;
use fs_format_fsp::parse_program;

use crate::Finding;

/// The format word a program file carries.
const PROGRAM_FORMAT: &str = "fsp/1";
/// The format word a frontend description carries.
const FRONTEND_FORMAT: &str = "fsf/1";

/// Check the program repo at `root` whose tracked files are `files` (relative, with `/`): every refusal, in order.
#[must_use]
pub fn check(root: &Path, files: &[String], links: &[String]) -> Vec<Finding> {
    let Ok(text) = fs::read_to_string(root.join("program.toml")) else {
        return vec![Finding::new(
            "program.toml",
            "program-parse",
            "the file cannot be read as UTF-8 text",
        )];
    };
    match format_word(&text) {
        Some(word) if word == PROGRAM_FORMAT => {}
        other => {
            let shown = other.unwrap_or_else(|| "(none)".to_owned());
            return vec![Finding::new(
                "program.toml",
                "format-word",
                format!("format is {shown}, not {PROGRAM_FORMAT}"),
            )];
        }
    }
    let program = match parse_program(&text) {
        Ok(program) => program,
        Err(error) => {
            return vec![Finding::new(
                "program.toml",
                "program-parse",
                error.to_string(),
            )]
        }
    };
    let mut findings = Vec::new();
    let mut named = BTreeSet::new();
    for frontend in program.frontends() {
        let path = frontend.description.as_str();
        named.insert(path.to_owned());
        findings.extend(description(root, files, path, frontend.name.as_str()));
    }
    findings.extend(unnamed(root, files, links, &named));
    findings
}

/// The `format` word of a TOML text; `None` when the text is not TOML or has no text `format`.
fn format_word(text: &str) -> Option<String> {
    let table: toml::Table = text.parse().ok()?;
    table.get("format")?.as_str().map(str::to_owned)
}

/// One named description: tracked, readable, a frontend header, and the name program.toml gives it.
fn description(root: &Path, files: &[String], path: &str, expected: &str) -> Vec<Finding> {
    if !files.iter().any(|f| f == path) {
        return vec![Finding::new(
            path,
            "description-missing",
            "program.toml names this description, but no such file is tracked",
        )];
    }
    let Ok(text) = fs::read_to_string(root.join(path)) else {
        return vec![Finding::new(
            path,
            "description-missing",
            "the tracked file cannot be read as UTF-8 text",
        )];
    };
    match parse_frontend(&text) {
        Ok(header) if header.name().as_str() == expected => Vec::new(),
        Ok(header) => vec![Finding::new(
            path,
            "description-name",
            format!(
                "the file is the frontend {}, program.toml names it {expected}",
                header.name().as_str()
            ),
        )],
        Err(error) => vec![Finding::new(path, "description-parse", error.to_string())],
    }
}

/// The largest tracked file the unnamed scan reads (a description is small; a bigger file is not one).
const SCAN_MOST: u64 = 1 << 20;

/// A tracked text file that says it is a frontend description (`format = "fsf/1"`) but that program.toml does not name, whatever its ending. A symbolic link is never read (it is its own finding).
fn unnamed(
    root: &Path,
    files: &[String],
    links: &[String],
    named: &BTreeSet<String>,
) -> Vec<Finding> {
    let mut found = Vec::new();
    for path in files {
        if path == "program.toml" || named.contains(path) || links.contains(path) {
            continue;
        }
        let full = root.join(path);
        if fs::metadata(&full).map_or(true, |meta| !meta.is_file() || meta.len() > SCAN_MOST) {
            continue;
        }
        let Ok(text) = fs::read_to_string(&full) else {
            continue;
        };
        if text.contains(FRONTEND_FORMAT) && format_word(&text).as_deref() == Some(FRONTEND_FORMAT)
        {
            found.push(Finding::new(
                path,
                "description-unnamed",
                "a frontend description that program.toml does not name",
            ));
        }
    }
    found
}
