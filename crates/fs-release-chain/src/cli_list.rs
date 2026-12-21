//! The two small commands `list` and `verify` of the command line.
//!
//! Pattern: Facade (each prints what the registry and the chain file say; nothing else).

use std::path::Path;

use crate::chain::Chain;
use crate::registry;

pub(crate) fn list() -> i32 {
    for s in registry::every() {
        let m = s.meta();
        println!(
            "{} risk={} reach={} undo={}",
            m.name,
            m.risk.word(),
            m.reach.word(),
            m.undo
        );
    }
    0
}

pub(crate) fn verify(path: &Path) -> i32 {
    match Chain::load(path) {
        Ok(c) => {
            println!(
                "DONE chain {} {} matches the program ({} commands)",
                c.chain,
                c.version,
                c.steps.len()
            );
            0
        }
        Err(e) => {
            println!("RED verify {e}");
            1
        }
    }
}
