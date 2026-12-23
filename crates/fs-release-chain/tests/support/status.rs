//! Helpers of the status tests: the shipped data files, the projection of the test world, small fact writers.

#![allow(dead_code)]

use std::fs;
use std::path::Path;

use fs_release_chain::ctx::{Ctx, Timing};
use fs_release_chain::meta::Reach;
use fs_release_chain::status::facts::Facts;
use fs_release_chain::status::state::StepState;
use fs_release_chain::status::words::Words;
use fs_release_chain::status::{steps, Status};

use crate::rows;
use crate::support::{git, run_json, World, SLUG};

pub fn data(file: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data")
        .join(file);
    fs::read_to_string(path).unwrap()
}

pub fn status_of(w: &World) -> Status {
    let specs = steps::parse(&data("build-status-steps.toml")).unwrap();
    let words = Words::parse(&data("build-status-words.toml"), "en").unwrap();
    let runner = w.runner();
    let ctx = Ctx::new(
        w.target(),
        Reach::Local,
        Timing::standard(),
        &runner,
        &w.clock,
    );
    let facts = Facts::read(&ctx).unwrap();
    Status::project(SLUG, "feat", &specs, &facts, &words).unwrap()
}

pub fn state(status: &Status, id: &str) -> StepState {
    status
        .lines
        .iter()
        .find(|l| l.id == id)
        .unwrap()
        .state
        .clone()
}

pub fn push_feat(w: &World) -> String {
    git(&w.work(), &["push", "--quiet", "origin", "unreviewed/feat"]);
    w.head()
}

pub fn green(w: &World, head: &str) {
    let all = [
        (1, "check", "unreviewed/feat", "completed", "success"),
        (2, "lint", "unreviewed/feat", "completed", "success"),
    ];
    w.runs(SLUG, &run_json(head, &all));
}

pub fn yes(w: &World, head: &str) {
    let base = rows::main_sha(w);
    rows::write(w, &[rows::row("fs-demo", head, &base, 1, "YES to land ff")]);
}
