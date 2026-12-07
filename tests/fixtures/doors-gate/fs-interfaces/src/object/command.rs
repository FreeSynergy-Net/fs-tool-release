//! Stub of the real module, same paths.
//!
//! Pattern: none (test fixture).

use crate::module::Context;
pub struct Command;
impl Command {
    pub fn stamped_by_connection(self, _who: Context) {}
    pub fn stamped_by_run(self, _who: Context) {}
}
