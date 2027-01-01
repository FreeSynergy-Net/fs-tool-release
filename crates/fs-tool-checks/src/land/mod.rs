//! Pattern: none (the land checks of the tool, one module each).
//!
//! The checks that decide whether a head may land. Each is a plain function over plain values; the land script calls them
//! beside its own rules (shadow) until five equal landings and a row.

pub mod carry_facts;
pub mod carry_proof;
pub mod shadow;
