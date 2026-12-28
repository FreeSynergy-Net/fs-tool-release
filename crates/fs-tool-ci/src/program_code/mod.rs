//! Pattern: Specification (module list of the gate `program-code`: a program repo holds no code; the predicate itself is the crate `fs-program-rule`, the list in `legacy`, the command in `run`).

mod data_repo;
mod families;
mod kinds;
mod legacy;
mod model;
mod run;
mod scan;

pub use families::{
    bare_floors, names_two_advisors, ratchet as families_ratchet, Bare, Families, Family,
};
pub use kinds::Kinds;
pub use legacy::{ratchet, Legacy, Library, List};
pub use model::{Counts, Finding, Level, Signal};
pub(crate) use run::git_show;
pub use run::{check, run, ProgramCodeArgs};
pub use scan::scan;
