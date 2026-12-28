//! Pattern: Command (the lint of CLAUDE-2-design section 7: no backend crate depends on a frontend crate).
//!
//! `fs-ci check-frontend-isolation [--dir <checkout>]` reads `data/frontend-isolation.toml` of this build and every `Cargo.toml` below the checkout. A crate that is
//! not a frontend crate and names a frontend crate as a dependency (any table, any target, the key or its `package` rename) is a finding. rc 0 = green,
//! 1 = a finding, 2 = bad input or an unreadable file (no answer is no pass).

mod data;
mod run;
mod scan;

pub use data::Data;
pub use run::{run, IsolationArgs};
pub use scan::findings;
