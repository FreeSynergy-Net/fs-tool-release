//! The step `all-green` against a fake runner (gh and git answers are canned): only success is green, nothing silent.

use std::collections::BTreeMap;
use std::io;
use std::path::PathBuf;

use fs_release_chain::ctx::{Ctx, Target, Timing};
use fs_release_chain::ledger::Ledger;
use fs_release_chain::meta::Reach;
use fs_release_chain::outcome::Stop;
use fs_release_chain::steps::{AllGreen, Frame, Step};
use fs_release_chain::sys::{Cmd, FakeClock, Out, Runner};

const HEAD: &str = "1111111111111111111111111111111111111111";
const OLD: &str = "2222222222222222222222222222222222222222";
const TREE: &str = "aaaa";

struct Fake {
    profile: Option<&'static str>,
    /// (id, workflow, status, conclusion, sha)
    runs: Vec<(u64, &'static str, &'static str, &'static str, &'static str)>,
    /// commit to tree
    trees: BTreeMap<&'static str, &'static str>,
}

impl Runner for Fake {
    fn run(&self, c: &Cmd) -> io::Result<Out> {
        let ok = |s: String| Out {
            code: 0,
            stdout: s,
            stderr: String::new(),
        };
        let no = Out {
            code: 1,
            stdout: String::new(),
            stderr: "error: none".into(),
        };
        let a: Vec<&str> = c.args.iter().map(String::as_str).collect();
        Ok(match (c.program.as_str(), a.as_slice()) {
            ("gh", ["run", "list", ..]) => {
                let rows: Vec<String> = self.runs.iter().map(|(id, w, s, k, sha)| format!(
                    r#"{{"databaseId":{id},"workflowName":"{w}","status":"{s}","conclusion":"{k}","headSha":"{sha}","headBranch":"b"}}"#)).collect();
                ok(format!("[{}]", rows.join(",")))
            }
            ("git", ["show", spec]) if spec.ends_with(":.fs/release.toml") => {
                self.profile.map_or(no, |p| ok(p.to_string()))
            }
            ("git", ["rev-parse", "--verify", "--quiet", spec]) => {
                let sha = spec.trim_end_matches("^{tree}");
                self.trees.get(sha).map_or(no, |t| ok((*t).to_string()))
            }
            _ => no,
        })
    }
}

fn target(slug: &str, dir: &std::path::Path) -> Target {
    Target {
        repo_dir: PathBuf::from("/nonexistent"),
        slug: slug.into(),
        branch: "b".into(),
        base: "main".into(),
        version: "0.0.1".into(),
        release_dir: PathBuf::new(),
        catalog_dir: None,
        catalog_slug: String::new(),
        verdict: None,
        run_id: None,
        runner_dir: PathBuf::new(),
        head: None,
        first_chain_ok: false,
        now_secs: 0,
        audit_log: PathBuf::new(),
        fake: false,
        state_dir: dir.to_path_buf(),
        prerelease: true,
        wrapper: Vec::new(),
    }
}

fn go(slug: &str, f: &Fake) -> (Result<String, Stop>, String) {
    let dir = tempfile::tempdir().unwrap();
    let clock = FakeClock::default();
    let ctx = Ctx::new(
        target(slug, dir.path()),
        Reach::Shared,
        Timing::standard(),
        f,
        &clock,
    );
    let ledger = Ledger::new(dir.path(), "0.0.1");
    let frame = Frame {
        ctx: &ctx,
        ledger: &ledger,
        head: HEAD,
    };
    let r = AllGreen.run(&frame);
    let file =
        std::fs::read_to_string(dir.path().join("all-green-1111111.txt")).unwrap_or_default();
    (r.map(|n| n.data["evidence"].clone()), file)
}

fn fake(
    profile: Option<&'static str>,
    runs: Vec<(u64, &'static str, &'static str, &'static str, &'static str)>,
) -> Fake {
    let trees = BTreeMap::from([(HEAD, TREE), (OLD, TREE)]);
    Fake {
        profile,
        runs,
        trees,
    }
}

const OURS: &str = "FreeSynergy-Net/fs-x";
const PROFILE: &str = "required = [\"check\", \"lint\"]\n";

#[test]
fn all_success_is_green_and_the_block_lists_every_run() {
    let f = fake(
        Some(PROFILE),
        vec![
            (1, "check", "completed", "success", HEAD),
            (2, "lint", "completed", "success", HEAD),
        ],
    );
    let (r, file) = go(OURS, &f);
    let block = r.unwrap();
    assert!(block.contains("run #1 check success sha") && block.contains("run #2 lint success"));
    assert_eq!(block, file, "the block is also left in a file");
}

#[test]
fn skipped_is_never_green() {
    for word in ["skipped", "neutral", "cancelled"] {
        let f = fake(
            Some(PROFILE),
            vec![
                (1, "check", "completed", "success", HEAD),
                (2, "lint", "completed", word, HEAD),
            ],
        );
        let (r, file) = go(OURS, &f);
        assert!(matches!(r, Err(Stop::Red { .. })), "{word} must be red");
        assert!(
            file.contains("RED"),
            "the evidence is kept for a red result"
        );
    }
}

#[test]
fn skipped_is_accepted_only_when_the_profile_lists_it_and_it_is_reported() {
    let p = "required = [\"check\"]\nnot_applicable = [\"release\"]\n";
    let rows = vec![
        (1, "check", "completed", "success", HEAD),
        (2, "release", "completed", "skipped", HEAD),
    ];
    let block = go(OURS, &fake(Some(p), rows.clone())).0.unwrap();
    assert!(block.contains("release skipped") && block.contains("not-applicable per profile"));
    // cancelled is never exempt, and an unlisted skipped one stays red
    let rows2 = vec![
        (1, "check", "completed", "success", HEAD),
        (2, "release", "completed", "cancelled", HEAD),
    ];
    assert!(matches!(
        go(OURS, &fake(Some(p), rows2)).0,
        Err(Stop::Red { .. })
    ));
    assert!(matches!(
        go(OURS, &fake(Some(PROFILE), rows)).0,
        Err(Stop::Red { .. })
    ));
}

#[test]
fn a_required_run_cannot_be_declared_not_applicable() {
    let p = "required = [\"check\"]\nnot_applicable = [\"check\"]\n";
    let f = fake(Some(p), vec![(1, "check", "completed", "skipped", HEAD)]);
    assert!(matches!(go(OURS, &f).0, Err(Stop::Red { .. })));
}

#[test]
fn without_a_profile_the_standard_rule_applies() {
    let f = fake(
        None,
        vec![
            (1, "check", "completed", "success", HEAD),
            (2, "other", "completed", "success", HEAD),
        ],
    );
    let block = go(OURS, &f).0.unwrap();
    assert!(block.contains("standard rule"));
    let bad = fake(
        None,
        vec![
            (1, "check", "completed", "success", HEAD),
            (2, "other", "completed", "failure", HEAD),
        ],
    );
    assert!(matches!(go(OURS, &bad).0, Err(Stop::Red { .. })));
}

#[test]
fn nothing_run_is_a_halt_not_green() {
    let none = fake(None, vec![(1, "check", "completed", "success", OLD)]);
    let mut other_tree = none;
    other_tree.trees.insert(OLD, "bbbb");
    assert!(
        matches!(go(OURS, &other_tree).0, Err(Stop::Halt { reason, .. }) if reason == "ci-missing")
    );
    let missing = fake(
        Some(PROFILE),
        vec![(1, "check", "completed", "success", HEAD)],
    );
    assert!(
        matches!(go(OURS, &missing).0, Err(Stop::Halt { reason, .. }) if reason == "ci-missing")
    );
    let running = fake(
        Some(PROFILE),
        vec![
            (1, "check", "completed", "success", HEAD),
            (2, "lint", "in_progress", "", HEAD),
        ],
    );
    assert!(
        matches!(go(OURS, &running).0, Err(Stop::Halt { reason, .. }) if reason == "ci-pending")
    );
}

#[test]
fn a_foreign_owner_is_red() {
    let f = fake(
        Some(PROFILE),
        vec![
            (1, "check", "completed", "success", HEAD),
            (2, "lint", "completed", "success", HEAD),
        ],
    );
    assert!(matches!(go("Stranger/fs-x", &f).0, Err(Stop::Red { .. })));
}

#[test]
fn a_run_of_a_commit_with_the_same_tree_counts_and_is_reported() {
    let f = fake(
        Some(PROFILE),
        vec![
            (1, "check", "completed", "success", HEAD),
            (2, "lint", "completed", "success", OLD),
        ],
    );
    let block = go(OURS, &f).0.unwrap();
    assert!(
        block.contains(&format!("tree-equal: {OLD} \u{2261} {HEAD}")),
        "{block}"
    );
    // a different tree is no proof
    let mut g = fake(
        Some(PROFILE),
        vec![
            (1, "check", "completed", "success", HEAD),
            (2, "lint", "completed", "success", OLD),
        ],
    );
    g.trees.insert(OLD, "bbbb");
    assert!(matches!(go(OURS, &g).0, Err(Stop::Halt { .. })));
}

#[test]
fn the_newest_run_of_a_workflow_decides() {
    let f = fake(
        None,
        vec![
            (1, "check", "completed", "failure", HEAD),
            (2, "check", "completed", "success", HEAD),
        ],
    );
    assert!(go(OURS, &f).0.is_ok());
    let g = fake(
        None,
        vec![
            (1, "check", "completed", "success", HEAD),
            (2, "check", "completed", "failure", HEAD),
        ],
    );
    assert!(matches!(go(OURS, &g).0, Err(Stop::Red { .. })));
}

mod after_fast_forward {
    use std::collections::BTreeSet;

    use fs_release_chain::gh::Run;
    use fs_release_chain::green::{judge, Input};
    use fs_release_chain::outcome::Stop;

    const HEAD: &str = "f392239e0a7328973a396dea8cbc11a33af07481";

    fn run(id: u64, workflow: &str, branch: &str) -> Run {
        Run {
            id,
            workflow: workflow.into(),
            status: "completed".into(),
            conclusion: "success".into(),
            head_sha: HEAD.into(),
            head_branch: branch.into(),
            event: "push".into(),
        }
    }

    /// The C13 case: after the fast-forward only the BRANCH runs of the head exist; all-green-main must halt `ci-missing` and SAY that the runs are on another branch.
    #[test]
    fn ci_missing_names_the_runs_on_other_branches() {
        let runs = [
            run(1, "check", "unreviewed/x"),
            run(2, "windows", "unreviewed/x"),
        ];
        let required = ["check".to_string(), "windows".to_string()];
        let equal = BTreeSet::new();
        let input = Input {
            slug: "FreeSynergy-Net/fs-x",
            head: HEAD,
            runs: &runs,
            tree_equal: &equal,
            required: &required,
            not_applicable: &[],
            defaulted: false,
            only_branch: Some("main"),
        };
        match judge(&input) {
            Err(Stop::Halt { reason, needs }) => {
                assert_eq!(reason, "ci-missing");
                assert!(needs.contains("only on other branches"), "{needs}");
                assert!(needs.contains("#1 check on unreviewed/x"), "{needs}");
            }
            other => panic!("{:?}", other.map(|_| ())),
        }
    }

    #[test]
    fn main_runs_make_it_green() {
        let runs = [
            run(1, "check", "unreviewed/x"),
            run(3, "check", "main"),
            run(4, "windows", "main"),
        ];
        let required = ["check".to_string(), "windows".to_string()];
        let equal = BTreeSet::new();
        let input = Input {
            slug: "FreeSynergy-Net/fs-x",
            head: HEAD,
            runs: &runs,
            tree_equal: &equal,
            required: &required,
            not_applicable: &[],
            defaulted: false,
            only_branch: Some("main"),
        };
        assert!(judge(&input).is_ok());
    }
}
