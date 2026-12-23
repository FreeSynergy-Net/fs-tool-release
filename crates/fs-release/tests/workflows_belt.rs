//! Pattern: none (test). The flows `program-scaffold-base`, `test-run` and the `output` of `release-flow` (bundle 0.0.7): the order, the gates,
//! the fixed trait (locked BEFORE the approval, the approval bound to its hash), the red loops with escalation, and that a missing result is
//! never green. Each rule has a counter-test on a changed copy. The flow `coordinator-round` is in `workflows_round.rs`.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;
use support::workflows::{read, step_body, step_names};

#[path = "workflows_belt/part1.rs"]
mod part1;
use part1::*;

#[path = "workflows_belt/part2.rs"]
mod part2;
