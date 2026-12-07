//! Stub with the paths of the real `fs-settings` (private modules, re-exported at the root, as there).
mod stub;
pub use stub::doors::{Admin, Settings, Surface};
pub use stub::ports::{InstanceStore, ProfileRecords, SettingsStore};
