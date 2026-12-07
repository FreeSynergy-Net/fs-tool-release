//! Settings of a caller that would turn the gate off without a word: refused. (`CLIPPY_CONF_DIR` is forced from the command line instead.)
//!
//! Pattern: Guard Clause - refuses a run that could be silently off.

use std::path::Path;

const WORDS: [&str; 3] = ["cap-lints", "CLIPPY_ARGS", "CLIPPY_CONF_DIR"];

fn names_a_switch(text: &str) -> Option<&'static str> {
    WORDS.into_iter().find(|w| text.contains(w))
}

fn walk(dir: &Path) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name();
        let path = entry.path();
        if !entry.file_type().map_err(|e| e.to_string())?.is_dir() {
            continue;
        }
        if name == ".cargo" {
            for file in ["config", "config.toml"] {
                if let Ok(text) = std::fs::read_to_string(path.join(file)) {
                    if let Some(word) = names_a_switch(&text) {
                        return Err(format!(
                            "{}: names {word}, which can switch the gate off; remove it",
                            path.join(file).display()
                        ));
                    }
                }
            }
        } else if name != "target" && name != ".git" {
            walk(&path)?;
        }
    }
    Ok(())
}

/// Looks at the environment and at every cargo config of the repo.
///
/// # Errors
/// A switch was found.
pub fn refuse(root: &Path) -> Result<(), String> {
    for var in [
        "RUSTFLAGS",
        "CARGO_ENCODED_RUSTFLAGS",
        "CARGO_BUILD_RUSTFLAGS",
    ] {
        if std::env::var(var).is_ok_and(|v| v.contains("cap-lints")) {
            return Err(format!(
                "{var} contains cap-lints, which switches the gate off"
            ));
        }
    }
    walk(root)
}
