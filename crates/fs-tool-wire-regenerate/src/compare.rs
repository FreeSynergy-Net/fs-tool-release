//! Compare the committed generated files with what the schemas generate now.
//!
//! Pattern: Specification - a pure comparison over two folders (the committed one and a scratch run).

use std::path::Path;

use crate::config::Config;
use crate::generate::run;

/// Regenerate into `scratch` and compare with the committed folder: the names of the files that differ, are missing, or are committed
/// without a schema. Empty: the committed code is what the schemas generate.
///
/// # Errors
/// As [`run`], or a folder that cannot be read.
pub fn check(config: &Config, base: &Path, scratch: &Path) -> Result<Vec<String>, String> {
    let _ = std::fs::remove_dir_all(scratch);
    let written = run(config, base, Some(scratch))?;
    let committed = base.join(&config.output_dir);
    let mut problems = Vec::new();
    for name in &written.files {
        let fresh =
            std::fs::read_to_string(scratch.join(name)).map_err(|e| format!("{name}: {e}"))?;
        match std::fs::read_to_string(committed.join(name)) {
            Ok(old) if old == fresh => {}
            Ok(_) => problems.push(format!("{name} differs from the committed file")),
            Err(_) => problems.push(format!("{name} is not committed")),
        }
    }
    if let Ok(entries) = std::fs::read_dir(&committed) {
        for entry in entries.flatten() {
            let file = entry.file_name().to_string_lossy().into_owned();
            if file.ends_with("_capnp.rs") && !written.files.contains(&file) {
                problems.push(format!("{file} is committed but no schema generates it"));
            }
        }
    }
    problems.sort();
    Ok(problems)
}
