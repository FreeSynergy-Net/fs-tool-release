//! The caller.
//!
//! Pattern: none (test fixture).

use fs_interfaces::module::Context;
use fs_settings::Surface;

pub fn save(who: &Context) {
    Surface::of(who).save();
}
