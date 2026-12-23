//! Pattern: none (test). The flow `program-new`: the 17 steps in the phases P0 to P6, an ADR reference and a `kind` on every step,
//! every objective agent step followed by an objective script check, jumps back as `switch`, the human stays human (server run,
//! acceptance), the missing flow `facette-anlegen` only as a TODO stub. Each rule has a counter-test on a changed copy.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;
use support::workflows::{assert_red, read, step_body, step_names};

#[path = "workflows_program_new/part1.rs"]
mod part1;
use part1::*;

#[path = "workflows_program_new/part2.rs"]
mod part2;
use part2::*;

#[path = "workflows_program_new/part3.rs"]
mod part3;
