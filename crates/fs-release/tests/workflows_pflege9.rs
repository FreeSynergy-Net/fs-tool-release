//! Pattern: none (test). Workflow maintenance run 2: the new flows `fault-diagnosis` (read-only diagnosis, no fix in the same run),
//! `branches-cleanup` (list and user script, the agents delete nothing), `people-intake` (consent only by the person) and the
//! extended `upstream-request` (proof, duplicates, English text without AI words, git-bug id, no pull request, no comment).
//! Every rule has a counter-test on the real file (step struck, in the wrong place, actor changed or the key phrase changed: red).
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;
use support::workflows::{assert_red, in_order, read, step_body, step_names};

#[path = "workflows_pflege9/part1.rs"]
mod part1;
use part1::*;

#[path = "workflows_pflege9/part2.rs"]
mod part2;
use part2::*;

#[path = "workflows_pflege9/part3.rs"]
mod part3;
use part3::*;

#[path = "workflows_pflege9/part4.rs"]
mod part4;
