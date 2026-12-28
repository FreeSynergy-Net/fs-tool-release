//! Helpers of the rebase-carry tests: a rowed branch, a `main` that moved on, the branch rebased on it, and the rows file with the machine line.

#![allow(dead_code)]

use std::fs;
use std::path::Path;

use crate::rows;
use crate::support::{git, World};

pub const YES: &str = "YES to land ff, no tag, on fully green CI at exactly this head";

/// What the rebase makes of the head.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Rebase {
    /// The same commits on the new main.
    Plain,
    /// An amended file: range-diff shows `!`.
    Changed,
    /// A merge commit that adds a file.
    Merged,
}

/// What differs from the good case.
pub struct Plan {
    /// The file the rowed commit adds.
    pub file: &'static str,
    /// The verdict of the old row.
    pub verdict: &'static str,
    /// No row for the commit that landed on `main` in between.
    pub skip_main_row: bool,
    /// What the rebase makes of the head.
    pub rebase: Rebase,
    /// Verdicts of extra rows after the old row: one that starts with `withdrawn` is about the old head, the others about another head of the repo.
    pub later: Vec<&'static str>,
    /// The machine line: `{old}` `{new}` stand for the shas.
    pub line: &'static str,
    /// Words that replace `read: the diff on main` in the notes of the old row.
    pub notes: &'static str,
    /// The class data of the release checkout is on its `origin/main`.
    pub seed: bool,
}

impl Default for Plan {
    fn default() -> Self {
        Plan {
            file: "work.txt",
            verdict: YES,
            skip_main_row: false,
            rebase: Rebase::Plain,
            later: vec![],
            line: "rebase-carry: {old} -> {new}, range-diff =, CI 4711\n",
            notes: "read: the diff on main",
            seed: true,
        }
    }
}

pub struct Carry {
    pub w: World,
    pub base: String,
    pub old: String,
    pub new: String,
}

/// The class data of the real tool, committed and pushed in the release checkout.
fn seed(w: &World) {
    let rel = w.root().join("rel");
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    fs::create_dir_all(rel.join("data")).unwrap();
    for name in ["review-depth.toml", "security-list.toml"] {
        fs::copy(data.join(name), rel.join("data").join(name)).unwrap();
    }
    git(&rel, &["add", "."]);
    git(&rel, &["commit", "--quiet", "-m", "class data"]);
    git(&rel, &["push", "--quiet", "origin", "main"]);
}

fn commit_file(dir: &Path, file: &str, text: &str) -> String {
    if let Some(parent) = Path::new(file).parent() {
        fs::create_dir_all(dir.join(parent)).unwrap();
    }
    fs::write(dir.join(file), text).unwrap();
    git(dir, &["add", "."]);
    git(dir, &["commit", "--quiet", "-m", file]);
    git(dir, &["rev-parse", "HEAD"])
}

/// Builds the world; the work tree stands on the rebased head.
pub fn build(plan: &Plan) -> Carry {
    let w = World::new();
    if plan.seed {
        seed(&w);
    }
    let dir = w.work();
    let base = git(&dir, &["rev-parse", "origin/main"]);
    git(&dir, &["checkout", "--quiet", "-b", "carry", &base]);
    let old = commit_file(
        &dir,
        plan.file,
        if Path::new(plan.file).extension().is_some_and(|e| e == "bin") {
            "a\0b\n"
        } else {
            "work\n"
        },
    );
    git(&dir, &["checkout", "--quiet", "-b", "side", &base]);
    let moved = commit_file(&dir, "other.txt", "other\n");
    git(&dir, &["push", "--quiet", "origin", "side:main"]);
    git(&dir, &["fetch", "--quiet", "origin"]);
    git(&dir, &["checkout", "--quiet", "carry"]);
    git(&dir, &["rebase", "--quiet", "origin/main"]);
    if plan.rebase == Rebase::Changed {
        fs::write(dir.join(plan.file), "other work\n").unwrap();
        git(&dir, &["commit", "--quiet", "--amend", "--no-edit", "-a"]);
    }
    if plan.rebase == Rebase::Merged {
        git(&dir, &["checkout", "--quiet", "-b", "extra"]);
        commit_file(&dir, "extra.txt", "extra\n");
        git(&dir, &["checkout", "--quiet", "carry"]);
        git(
            &dir,
            &["merge", "--quiet", "--no-ff", "-m", "merge", "extra"],
        );
    }
    let new = w.head();
    let first = rows::row("fs-demo", &old, &base, 1, plan.verdict);
    let mut table = vec![first.replace("read: the diff on main", plan.notes)];
    if !plan.skip_main_row {
        table.push(rows::row("fs-demo", &moved, &base, 1, YES));
    }
    for verdict in &plan.later {
        let head = if verdict.starts_with("withdrawn") {
            &old
        } else {
            &base
        };
        table.push(rows::row("fs-demo", head, &base, 1, verdict));
    }
    table.push(plan.line.replace("{old}", &old).replace("{new}", &new));
    rows::write(&w, &table);
    Carry { w, base, old, new }
}
