//! The profile rotation of `check.yml` ([TESTPROFILE-REIHUM]): input, place, the wiring into the gates step and the shell block itself,
//! run in a throw-away git repo with `origin/main` and n commits on the branch. Mutants of the block (wrong modulo, n = 0 handling) must fail the matrix.

use std::fs;
use std::path::Path;
use std::process::Command;

use serde_norway::Value;

const LIST: [&str; 3] = ["picture", "platform", "time"];

fn workflow() -> Value {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/check.yml");
    serde_norway::from_str(&fs::read_to_string(p).unwrap()).unwrap()
}

fn steps(w: &Value) -> Vec<Value> {
    w["jobs"]["check"]["steps"].as_sequence().unwrap().clone()
}

fn block() -> String {
    let s = steps(&workflow());
    let step = s
        .iter()
        .find(|s| s["id"].as_str() == Some("rotation"))
        .unwrap();
    step["run"].as_str().unwrap().to_string()
}

fn git(dir: &Path, args: &[&str]) {
    let st = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(args)
        .status()
        .unwrap();
    assert!(st.success(), "git {args:?}");
}

/// Runs `code` on a branch with `n` commits over origin/main; returns (rc, outputs file, step summary).
fn run(code: &str, n: u32, reference: &str, forced: &str) -> (i32, String, String) {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    git(p, &["init", "-q", "-b", "main"]);
    git(p, &["commit", "-q", "--allow-empty", "-m", "base"]);
    git(p, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    for i in 0..n {
        git(
            p,
            &["commit", "-q", "--allow-empty", "-m", &format!("c{i}")],
        );
    }
    let (out, sum) = (p.join("out"), p.join("sum"));
    let rc = Command::new("bash")
        .current_dir(p)
        .args(["-c", code])
        .env("REF", reference)
        .env("FORCED", forced)
        .env("GITHUB_OUTPUT", &out)
        .env("GITHUB_STEP_SUMMARY", &sum)
        .status()
        .unwrap()
        .code()
        .unwrap();
    let rd = |f: &Path| fs::read_to_string(f).unwrap_or_default();
    (rc, rd(&out), rd(&sum))
}

/// True when the block gives list[(n - 1) mod 3] for n = 1..9 and picture for n = 0, and the line says `profile-reihum: <profile> n=<n>`.
fn matrix_ok(code: &str) -> bool {
    (0..=9u32).all(|n| {
        let want = LIST[(n.max(1) as usize - 1) % 3];
        let (rc, out, sum) = run(code, n, "refs/heads/unreviewed/x", "");
        let line = format!("profile-reihum: {want} n={n}");
        rc == 0
            && out.contains(&format!("extra={want}\n"))
            && out.contains(&line)
            && sum.contains(&line)
    })
}

#[test]
fn input_place_and_wiring() {
    let w = workflow();
    let input = &w["on"]["workflow_call"]["inputs"]["profile_extra"];
    assert_eq!(input["default"].as_str(), Some(""));
    let d = input["description"].as_str().unwrap();
    assert!(
        d.contains("picture -> platform -> time") && d.contains("off"),
        "{d}"
    );
    let s = steps(&w);
    let at = |id: &str| s.iter().position(|s| s["id"].as_str() == Some(id)).unwrap();
    assert!(at("rotation") < at("gates-fmt-clippy"), "before the gates");
    let also = s[at("gates-fmt-clippy")]["with"]["also-profile"]
        .as_str()
        .unwrap();
    assert_eq!(also, "${{ steps.rotation.outputs.extra }}");
    let all = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/check.yml"),
    )
    .unwrap();
    assert!(
        all.contains("profile-reihum-ergebnis") && all.contains("nicht-definiert"),
        "result line in the summary"
    );
    assert!(
        block().lines().count() <= 18,
        "at most about 15 lines of shell"
    );
}

#[test]
fn the_rotation_by_commit_count() {
    assert!(matrix_ok(&block()));
}

#[test]
fn mutants_fail_the_matrix() {
    let b = block();
    assert!(b.contains("(n - 1) % 3"), "the mutant needle exists");
    assert!(
        !matrix_ok(&b.replace("(n - 1) % 3", "n % 3")),
        "wrong modulo survived"
    );
    assert!(
        !matrix_ok(&b.replace("n > 0 ? (n - 1) % 3 : 0", "(n - 1) % 3")),
        "n = 0 handling survived"
    );
    assert!(
        !matrix_ok(&b.replace("(n - 1) % 3", "(n - 1) % 2")),
        "modulo 2 survived"
    );
}

#[test]
fn main_tag_forced_off_and_bad_name() {
    let b = block();
    let (rc, out, sum) = run(&b, 3, "refs/heads/main", "");
    assert!(
        rc == 0 && out.contains("extra=security\n") && sum.contains("profile-reihum: security"),
        "{out}"
    );
    for forced in ["off", "time"] {
        let (rc, out, _) = run(&b, 3, "refs/heads/main", forced);
        assert!(
            rc == 0 && out.contains("extra=security\n"),
            "main ignores profile_extra: {out}"
        );
    }
    let (rc, out, _) = run(&b, 3, "refs/tags/v1", "");
    assert!(
        rc == 0 && out.contains("extra=\n") && out.contains("profile-reihum: none"),
        "{out}"
    );
    let (_, out, _) = run(&b, 3, "refs/heads/unreviewed/x", "time");
    assert!(out.contains("extra=time\n"), "{out}");
    let (_, out, _) = run(&b, 3, "refs/heads/unreviewed/x", "off");
    assert!(
        out.contains("extra=\n") && out.contains("profile-reihum: none"),
        "{out}"
    );
    let (rc, out, _) = run(&b, 3, "refs/heads/unreviewed/x", "Bad;name");
    assert!(rc != 0 && !out.contains("extra="), "{out}");
}

/// Every push on `unreviewed/**` runs `security`: the input is wired to the merge base, and forcing or switching off the extra profile does not drop it.
#[test]
fn security_runs_on_every_branch_push() {
    let s = steps(&workflow());
    let gates = s
        .iter()
        .find(|s| s["id"].as_str() == Some("gates-fmt-clippy"))
        .unwrap();
    let profiles = gates["with"]["land-profiles"].as_str().unwrap();
    assert!(
        profiles.contains(
            "startsWith(github.ref, 'refs/heads/unreviewed/') && 'picture platform security'"
        ),
        "{profiles}"
    );
    assert!(!profiles.contains("inputs.profile_extra"), "{profiles}");
    let base = gates["with"]["land-base"].as_str().unwrap();
    assert!(base.contains("steps.rotation.outputs.base"), "{base}");
    let b = block();
    let (_, out, _) = run(&b, 2, "refs/heads/unreviewed/x", "off");
    let sha = out.lines().find_map(|l| l.strip_prefix("base=")).unwrap();
    assert!(
        sha.len() == 40 && sha.bytes().all(|c| c.is_ascii_hexdigit()),
        "{out}"
    );
    let (_, out, _) = run(&b, 2, "refs/heads/unreviewed/x", "security");
    assert!(out.contains("extra=\n"), "not run twice: {out}");
}
