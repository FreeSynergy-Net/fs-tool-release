//! Pattern: Repository (file implementation) – a directory with one TOML file per run, named by the run id. INTERIM: the
//! store of the object layer (step 1) replaces it; the directory comes from `data/runs.toml` or `--runs-dir`.

use std::fs;
use std::path::{Path, PathBuf};

use crate::runs::{ErrorEntry, Head, RunError, RunId, RunRecord, RunStore};

/// The runs of one directory.
#[derive(Debug, Clone)]
pub struct FileRunStore {
    dir: PathBuf,
}

impl FileRunStore {
    #[must_use]
    pub fn new(dir: PathBuf) -> FileRunStore {
        FileRunStore { dir }
    }

    fn file(&self, id: &RunId) -> PathBuf {
        self.dir.join(format!("{}.toml", id.as_str()))
    }

    /// The errors file of a run at a head: `<id>.<head>.errors` (no `.toml` ending, so `all` never reads it as a run).
    fn errors_file(&self, id: &RunId, head: &Head) -> PathBuf {
        self.dir
            .join(format!("{}.{}.errors", id.as_str(), head.as_str()))
    }
}

fn io(path: &Path, e: &dyn std::fmt::Display) -> RunError {
    RunError::new("err.io", &[&path.display().to_string(), &e.to_string()])
}

fn read(path: &Path) -> Result<RunRecord, RunError> {
    let text = fs::read_to_string(path).map_err(|e| io(path, &e))?;
    toml::from_str(&text)
        .map_err(|e| RunError::new("err.record", &[&path.display().to_string(), &e.to_string()]))
}

impl RunStore for FileRunStore {
    fn save(&self, record: &RunRecord) -> Result<(), RunError> {
        fs::create_dir_all(&self.dir).map_err(|e| io(&self.dir, &e))?;
        let text = toml::to_string(record).map_err(|e| io(&self.dir, &e))?;
        let path = self.file(record.id());
        fs::write(&path, text).map_err(|e| io(&path, &e))
    }

    fn load(&self, id: &RunId) -> Result<Option<RunRecord>, RunError> {
        let path = self.file(id);
        if path.is_file() {
            read(&path).map(Some)
        } else {
            Ok(None)
        }
    }

    fn save_errors(&self, id: &RunId, head: &Head, errors: &[ErrorEntry]) -> Result<(), RunError> {
        fs::create_dir_all(&self.dir).map_err(|e| io(&self.dir, &e))?;
        let path = self.errors_file(id, head);
        let text = ErrorEntry::write_list(errors, &path.display().to_string())?;
        fs::write(&path, text).map_err(|e| io(&path, &e))
    }

    fn errors(&self, id: &RunId, head: &Head) -> Result<Vec<ErrorEntry>, RunError> {
        let path = self.errors_file(id, head);
        if !path.is_file() {
            return Ok(Vec::new());
        }
        let text = fs::read_to_string(&path).map_err(|e| io(&path, &e))?;
        ErrorEntry::parse_list(&text, &path.display().to_string())
    }

    fn all(&self) -> Result<Vec<RunRecord>, RunError> {
        if !self.dir.is_dir() {
            return Ok(Vec::new());
        }
        let entries = fs::read_dir(&self.dir).map_err(|e| io(&self.dir, &e))?;
        let mut files: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "toml"))
            .collect();
        files.sort();
        files.iter().map(|p| read(p)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::FileRunStore;
    use crate::runs::{KindSet, RunId, RunKind, RunRecord, RunStore};

    fn record() -> RunRecord {
        let kind = RunKind::parse("build", &KindSet::from_words(["build"])).unwrap();
        RunRecord::new(
            RunId::of("Org/fs-demo", "unreviewed/x").unwrap(),
            kind,
            "Org/fs-demo",
            "unreviewed/x",
            Some("BW-3"),
            42,
        )
    }

    #[test]
    fn a_record_makes_the_round_trip_in_a_directory() {
        let tmp = tempfile::tempdir().unwrap();
        let store = FileRunStore::new(tmp.path().join("runs"));
        assert_eq!(store.all().unwrap().len(), 0);
        let rec = record();
        store.save(&rec).unwrap();
        assert_eq!(store.load(rec.id()).unwrap(), Some(rec.clone()));
        assert_eq!(
            store.find("org/FS-demo", "unreviewed/x").unwrap(),
            Some(rec)
        );
        assert_eq!(store.find("Org/fs-demo", "other").unwrap(), None);
    }
}
