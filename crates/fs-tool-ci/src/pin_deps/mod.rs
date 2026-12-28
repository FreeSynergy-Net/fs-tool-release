//! Pattern: Command (the registry-version pins of a repo: every dependency on a named crate gets the given minimum version, and a minimum is NEVER lowered).
//!
//! `fs-release pin-deps [DIR] --set NAME=VERSION ...` edits the `Cargo.toml` files of a checkout in place, line by line, so comments and layout stay
//! (a pin round is one commit per repo: the diff shows only the versions). The old minimum of a requirement is its lowest bound (`0.7.0`, `^0.14.4`, `>=0.11.0, <0.13.0`);
//! when it is already at or above the given version the line is left alone and reported as `kept`. `--check` writes nothing and ends rc 1 when a line would change.
//! The crate names are used as written (`fs-kernel-types`); a retired old name that `--set` names by its new name is renamed (key, `package`, table header, feature strings), the Rust paths that still use it are only listed.

mod edit;
mod names;
mod registry;
mod run;

pub use edit::{edit, Edited, Outcome};
pub use registry::{count_dir, switch_dir, Counted, Switch, Switched};
pub use run::{run, PinDepsArgs};
