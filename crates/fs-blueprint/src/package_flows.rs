//! Pattern: Builder (the optional `workflows/` of a module folder: its flow files, shipped into the shared folder the workflow service reads by default).

use crate::package_module::{check_plain_dir, dir};
use crate::package_rpm::tree;
use crate::rpm_spec::SpecFile;
use std::path::Path;

/// The folder `fs-workflow-service` reads by default (`data/default-sources.txt`; one place table: Unix `/usr/share/freesynergy`).
/// The flow files lie directly in it. The shared folder `/usr/share/freesynergy` belongs to `freesynergy-filesystem`; this folder belongs to the package that ships into it.
pub const WORKFLOWS_SHARE: &str = "/usr/share/freesynergy/workflows";

/// Optional `workflows/` of the module folder: every plain file goes to `WORKFLOWS_SHARE` (0644, root:root). No `workflows/` folder: nothing changes.
/// A link or a folder with a link below it is refused (it could pull a file of the build machine into a signed package); a folder inside is refused too (the flow files lie directly in the shared folder).
///
/// # Errors
/// A text when `workflows/` is not a plain folder, has a link, a subfolder, or a file that is not text.
pub(crate) fn pack_workflows(folder: &Path, files: &mut Vec<SpecFile>) -> Result<(), String> {
    let src = folder.join("workflows");
    if std::fs::symlink_metadata(&src).is_err() {
        return Ok(());
    }
    check_plain_dir(&src)?;
    let list = std::fs::read_dir(&src).map_err(|e| format!("{}: {e}", src.display()))?;
    for e in list.flatten() {
        let meta = e
            .path()
            .symlink_metadata()
            .map_err(|x| format!("{}: {x}", e.path().display()))?;
        if !meta.is_file() {
            return Err(format!(
                "{}: only plain files are packed (no folder, no link)",
                e.path().display()
            ));
        }
    }
    files.push(dir(WORKFLOWS_SHARE));
    tree(&src, WORKFLOWS_SHARE, files)
}
