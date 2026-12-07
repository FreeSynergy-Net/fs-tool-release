//! Pattern: Strategy – the link mode of a target as an object: `separate` (a cell is one package) or `bundled`
//! (a cell is a program with its module set in one process, e.g. iOS).

use fs_kernel_catalogs::registry::Keyed;
use fs_kernel_catalogs::software::{Declaration, PackageName};

/// Says what goes INTO one cell. A third mode (e.g. modules as WebAssembly components with one host per target) is a
/// third object; the plan and the stages stay as they are.
pub trait LinkMode: Keyed + Send + Sync {
    /// The packages whose files are packed into the cell of this declaration: the package alone (`separate`) or the
    /// package and its modules (`bundled`).
    fn members(&self, declaration: &Declaration) -> Vec<PackageName>;

    /// True when the modules of a declaration have to exist as their own cells for the same target (`separate`).
    /// The plan reports a finding when such a module does not declare the target.
    fn modules_need_cells(&self) -> bool;
}
