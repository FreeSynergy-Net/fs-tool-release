//! Pattern: Repository – the bundle is read from the folder once (pages sorted by path), and every check gets the same read-only view.

use std::fs;
use std::path::{Path, PathBuf};

use walkdir::WalkDir;

use crate::finding::PagePath;
use crate::page::Page;

#[derive(Debug)]
pub struct Bundle {
    pub root: PathBuf,
    /// Every `.md` file, sorted by path.
    pub pages: Vec<Page>,
    /// Every file of the bundle (any kind), sorted.
    pub files: Vec<PagePath>,
    /// Every folder below the root ("" is the root), sorted.
    pub folders: Vec<PagePath>,
}

impl Bundle {
    /// # Errors
    /// The folder or a page cannot be read (the text names the path).
    pub fn load(root: &Path) -> Result<Self, String> {
        let mut pages = Vec::new();
        let mut files = Vec::new();
        let mut folders = vec![PagePath::new("")];
        for entry in WalkDir::new(root).sort_by_file_name() {
            let entry = entry.map_err(|e| format!("{}: {e}", root.display()))?;
            let Ok(rel) = entry.path().strip_prefix(root) else {
                continue;
            };
            let rel = PagePath::new(rel.to_string_lossy());
            if rel.as_str().is_empty() || rel.as_str().split('/').any(|c| c.starts_with('.')) {
                continue;
            }
            if entry.file_type().is_dir() {
                folders.push(rel);
            } else if entry.file_type().is_file() {
                if entry
                    .path()
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("md"))
                {
                    let text = fs::read_to_string(entry.path())
                        .map_err(|e| format!("{}: {e}", entry.path().display()))?;
                    pages.push(Page::parse(rel.clone(), text));
                }
                files.push(rel);
            }
        }
        pages.sort_by(|a, b| a.path.cmp(&b.path));
        files.sort();
        folders.sort();
        Ok(Self {
            root: root.to_path_buf(),
            pages,
            files,
            folders,
        })
    }

    #[must_use]
    pub fn has_file(&self, path: &str) -> bool {
        self.files.iter().any(|f| f.as_str() == path)
    }

    #[must_use]
    pub fn has_folder(&self, path: &str) -> bool {
        self.folders.iter().any(|f| f.as_str() == path)
    }
}
