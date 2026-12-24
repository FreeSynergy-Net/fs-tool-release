//! Pattern: Guard (RAII: a folder a step made for itself goes away on every way out, an early `?` included).

use std::fs;
use std::path::PathBuf;

/// Removes the folder (with everything in it) when it is dropped; a folder that is already gone is no error.
#[derive(Debug)]
pub struct RemoveOnDrop(pub PathBuf);

impl Drop for RemoveOnDrop {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
