//! Pattern: none (test). Workflow maintenance run 3: `base-version` (step `hauptansicht`, picture pair gate, test `server-unresponsive`,
//! bundle switch before `release`, head rules), the new flow `pipelines` (lanes round in fs-tasks) and the `chain-rebase` hint in `catalog`.
//! Every rule has a counter-test (step struck, in the wrong place, or the key phrase changed: red).
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;
use support::workflows::{assert_red, in_order, read, step_body, step_names};

#[path = "workflows_pflege8/part1.rs"]
mod part1;
use part1::*;

#[path = "workflows_pflege8/part2.rs"]
mod part2;
