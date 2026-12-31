//! Pattern: Facade (the three commands of the binary over the library: `mode`, `check`, `legal-paths`; exit 0 green, 1 red, 2 the repo kind could not be read).

use std::path::Path;

use crate::{files, legal_path, mode, program, Finding, Mode};

/// Run `command` on the repo at `root`; the exit code.
#[must_use]
pub fn run(command: &str, root: &Path) -> i32 {
    let files = match files::tracked(root) {
        Ok(files) => files,
        Err(message) => {
            eprintln!("fs-tool-program-data: {message}");
            return 2;
        }
    };
    match command {
        "mode" => {
            let found = mode::detect(&files);
            println!("{}", found.word());
            0
        }
        "check" | "legal-paths" => {
            let links = match files::symlinks(root) {
                Ok(links) => links,
                Err(message) => {
                    eprintln!("fs-tool-program-data: {message}");
                    return 2;
                }
            };
            let mut findings = if command == "check" {
                checked(root, &files, &links)
            } else {
                legal_path::check(&files)
            };
            findings.extend(links.iter().map(|path| {
                Finding::new(
                    path,
                    "path-symlink",
                    "a tracked symbolic link: Windows writes it as a text file",
                )
            }));
            report(&findings)
        }
        other => {
            eprintln!(
                "fs-tool-program-data: unknown command {other}: use mode, check or legal-paths"
            );
            2
        }
    }
}

/// The findings of `check`: the mode first (an unknown mode is refused, a repo that is not a program is a misuse), then the program rules.
fn checked(root: &Path, files: &[String], links: &[String]) -> Vec<Finding> {
    match mode::detect(files) {
        Mode::ProgramData => program::check(root, files, links),
        Mode::Unknown => vec![Finding::new(
            "",
            "mode-unknown",
            format!("program.toml beside {}: neither clean program data (descriptions only) nor a repo without program.toml; refused", mode::beside(files).join(", ")),
        )],
        Mode::NotProgram => vec![Finding::new("", "mode-unknown", "no program.toml (or a Cargo.toml beside it): this is not the program data mode")],
    }
}

/// Print the findings; the exit code.
fn report(findings: &[Finding]) -> i32 {
    for finding in findings {
        println!("{finding}");
    }
    i32::from(!findings.is_empty())
}
