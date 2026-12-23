//! Pattern: Specification + Generated Code (the gate `pointers`: the pointer crate of a published old name is a generated WORKSPACE MEMBER of the repo that owns the new crate; the ONE definition of its text is the crate `fs-tool-pointer-text`).
//!
//! `fs-release check-pointers [DIR] --repo R [--map FILE]` is red when a published row of the map for repo R has no committed member, or the member differs from the
//! text derived from the map and the workspace (a hand edit, a stale version), or a stray member is there. `--write` produces the members (and the glob in the workspace
//! `members`), so the committed copy is always the tool output, like committed regenerated code. All values (registry, edition, licence, repository, member folder) are DATA of
//! the `[pointer]` table of the map; the version is the workspace version (`version.workspace = true`, the version line continues). R-7 removes the members again.

mod run;
#[cfg(test)]
mod tests_pointers;
mod workspace;

pub use fs_tool_pointer_text::{expected, Map, Pair, PointerData};
pub use run::{check, run, write, PointersArgs};
