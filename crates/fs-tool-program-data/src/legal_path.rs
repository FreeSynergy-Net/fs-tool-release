//! Pattern: Specification (one predicate per path: can this file be written on every platform, Windows included? Linux sees Windows-illegal names, so one step runs everywhere).

use std::collections::BTreeMap;

use crate::Finding;

/// The longest tracked path (relative to the root) that still fits a Windows checkout under a normal runner root.
const MAX_PATH: usize = 200;
/// The device names Windows reserves, with or without an extension.
const RESERVED: [&str; 30] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9", "CONIN$",
    "CONOUT$", "COM¹", "COM²", "COM³", "LPT¹", "LPT²", "LPT³",
];

/// Every refusal for the tracked `files`: a reserved name, a character Windows refuses, a trailing dot or space, a path that is too long, two paths or two folders that differ only by case.
#[must_use]
pub fn check(files: &[String]) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut lowered: BTreeMap<String, String> = BTreeMap::new();
    for path in files {
        if let Some(message) = refusal(path) {
            findings.push(Finding::new(path, "path-illegal", message));
        }
        // every prefix of the path (each folder and the file itself): two spellings of one folder merge on Windows
        let mut prefix = String::new();
        for part in path.split('/') {
            if !prefix.is_empty() {
                prefix.push('/');
            }
            prefix.push_str(part);
            match lowered.get(&prefix.to_lowercase()) {
                Some(first) if *first != prefix => findings.push(Finding::new(
                    path,
                    "path-case-clash",
                    format!("{prefix} differs from {first} only by case"),
                )),
                Some(_) => {}
                None => {
                    lowered.insert(prefix.to_lowercase(), prefix.clone());
                }
            }
        }
    }
    findings.dedup();
    findings
}

/// Why one path is refused, or `None`.
fn refusal(path: &str) -> Option<String> {
    if path.len() > MAX_PATH {
        return Some(format!("{} bytes, longer than {MAX_PATH}", path.len()));
    }
    for part in path.split('/') {
        if part
            .chars()
            .any(|c| c.is_control() || "<>:\"\\|?*".contains(c))
        {
            return Some(format!(
                "{part}: holds a control character or one of < > : \" \\ | ? *"
            ));
        }
        if part.ends_with('.') || part.ends_with(' ') {
            return Some(format!("{part}: ends in a dot or a space"));
        }
        let stem = part.split('.').next().unwrap_or(part).trim_end();
        if RESERVED.iter().any(|name| name.eq_ignore_ascii_case(stem)) {
            return Some(format!("{part}: a device name Windows reserves"));
        }
    }
    None
}
