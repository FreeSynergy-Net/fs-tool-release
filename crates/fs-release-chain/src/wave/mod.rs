//! Pattern: Value object + Specification – the WAVE FILE: one data file per wave, written by the tool, that names every repo of the org, every string the wave
//! changes and how often each stands in each repo. This module is the shape (parse) and its floors (`findings`); the lister, the counter and the commands come in
//! later heads. A wave file that is not read by this shape, or that has a finding, is never used.

mod floors;
mod model;

pub use floors::findings;
pub use model::{parse, Meta, Pattern, RepoRow, State, Wave, KINDS, REASONS};
