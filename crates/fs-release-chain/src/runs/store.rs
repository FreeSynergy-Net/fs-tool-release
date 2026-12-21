//! Pattern: Repository – where runs are kept. ONE implementation today (`FileRunStore`, interim); object-layer step 1 brings
//! the real one behind the same trait, so no caller changes.

use crate::runs::{RunError, RunId, RunRecord};

/// The run store.
pub trait RunStore {
    /// Writes the record (a new one or a changed one).
    ///
    /// # Errors
    /// `err.io` when it cannot be written.
    fn save(&self, record: &RunRecord) -> Result<(), RunError>;

    /// The record of `id`, `None` when there is none.
    ///
    /// # Errors
    /// `err.io` / `err.record` when the file cannot be read or is damaged.
    fn load(&self, id: &RunId) -> Result<Option<RunRecord>, RunError>;

    /// Every record, sorted by id.
    ///
    /// # Errors
    /// As [`RunStore::load`].
    fn all(&self) -> Result<Vec<RunRecord>, RunError>;

    /// The run of `branch` in `repo`, `None` when there is none.
    ///
    /// # Errors
    /// As [`RunStore::all`].
    fn find(&self, repo: &str, branch: &str) -> Result<Option<RunRecord>, RunError> {
        Ok(self.all()?.into_iter().find(|r| r.is_for(repo, branch)))
    }
}
