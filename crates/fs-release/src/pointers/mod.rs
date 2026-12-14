//! Pattern: Specification + Generated Code (the gate `pointers`: the pointer crate of a published old name is a generated WORKSPACE MEMBER of the repo that owns the new crate; this module is the ONE definition of its text).
//!
//! `fs-release check-pointers [DIR] --repo R [--map FILE]` is red when a published row of the map for repo R has no committed member, or the member differs from the
//! text derived from the map and the workspace (a hand edit, a stale version), or a stray member is there. `--write` produces the members (and the glob in the workspace
//! `members`), so the committed copy is always the tool output, like committed regenerated code. All values (registry, edition, licence, repository, member folder) are DATA of
//! the `[pointer]` table of the map; the version is the workspace version (`version.workspace = true`, the version line continues). R-7 removes the members again.

mod map;
mod run;
#[cfg(test)]
mod tests_pointers;
mod text;
mod workspace;

pub use map::{Map, Pair, PointerData};
pub use run::{check, run, write, PointersArgs};
pub use text::expected;
