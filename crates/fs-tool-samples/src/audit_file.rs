//! Pattern: Guard (a file a sample record names, `{ file = ".." }`, as the object host confines it, and stricter: directly inside the `samples/` folder beside
//! the sample file, a plain file, at most [`SAMPLE_FILE_MAX`] bytes). Returns the problem and its fix, or nothing.

use std::path::{Component, Path};

use crate::limits::SAMPLE_FILE_MAX;
use crate::rules::file_name_refused;

/// The folder of the files a sample file names, beside it.
pub const FILES_FOLDER: &str = "samples";

/// The problem of the file `name` in the folder `samples` and its fix; `None`: the host finds it.
#[must_use]
pub fn file_problem(samples: &Path, name: &str) -> Option<(String, String)> {
    let plain = !file_name_refused(name)
        && Path::new(name)
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
    let escapes = || {
        Some((
            format!("the file name `{name}` is no plain name directly inside `{FILES_FOLDER}/` and may leave it"),
            format!("name a file directly inside `{FILES_FOLDER}/` (no `/`, no `\\`, no `..`)"),
        ))
    };
    if !plain {
        return escapes();
    }
    let missing = || {
        Some((
            format!("the file `{FILES_FOLDER}/{name}` does not exist"),
            format!(
                "put the file into `{FILES_FOLDER}/` beside the sample file, or remove the field"
            ),
        ))
    };
    let Ok(root) = samples.canonicalize() else {
        return missing();
    };
    let Ok(file) = root.join(name).canonicalize() else {
        return missing();
    };
    if !file.starts_with(&root) {
        return escapes();
    }
    match std::fs::metadata(&file) {
        Ok(meta) if !meta.is_file() => missing(),
        Ok(meta) if meta.len() > SAMPLE_FILE_MAX => Some((
            format!(
                "the file `{FILES_FOLDER}/{name}` has {} bytes, more than {SAMPLE_FILE_MAX}",
                meta.len()
            ),
            "make the file smaller (at most 8 MiB)".to_owned(),
        )),
        Ok(_) => None,
        Err(_) => missing(),
    }
}
