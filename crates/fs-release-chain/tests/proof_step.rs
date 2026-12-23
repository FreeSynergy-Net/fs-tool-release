//! Test of the step `ls-remote-proof` with a scripted runner (`git ls-remote` answers what the test says). Each test is a
//! mutant guard: the check removed or turned around makes it red.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

#[path = "support/scripted.rs"]
mod scripted;
mod support;

use fs_release_chain::outcome::Stop;
use fs_release_chain::steps::LsRemoteProof;
use scripted::{red_line, run_step, Scripted};
use support::World;

// ---- ls-remote-proof ----
fn answer(main: &str, tag: Option<&str>) -> String {
    let tag = tag.map_or(String::new(), |t| format!("{t}\trefs/tags/v0.0.9^{{}}\n"));
    format!("{main}\trefs/heads/main\n{tag}")
}

#[test]
fn ls_remote_proof_green_only_when_branch_and_tag_target_show_the_head() {
    let w = World::new();
    let h = w.head();
    let mut r = Scripted::new(&w);
    r.ls_remote = answer(&h, Some(&h));
    let text = run_step(&w, &r, &LsRemoteProof, "0.0.9").unwrap();
    assert!(text.contains(&format!("refs/heads/main {h}")), "{text}");
    assert!(
        text.contains(&format!("refs/tags/v0.0.9^{{}} {h}")),
        "{text}"
    );
    assert!(r.called("ls-remote origin refs/heads/main refs/tags/v0.0.9^{}"));
}

#[test]
fn ls_remote_proof_is_red_for_another_sha_a_missing_tag_or_a_missing_branch() {
    let w = World::new();
    let h = w.head();
    let other = "a".repeat(40);
    let mut r = Scripted::new(&w);
    r.ls_remote = answer(&other, Some(&h));
    assert!(red_line(run_step(&w, &r, &LsRemoteProof, "0.0.9"))
        .contains("refs/heads/main is at aaaaaaa"));
    r.ls_remote = answer(&h, Some(&other));
    assert!(red_line(run_step(&w, &r, &LsRemoteProof, "0.0.9"))
        .contains("refs/tags/v0.0.9^{} is at aaaaaaa"));
    r.ls_remote = answer(&h, None);
    assert!(red_line(run_step(&w, &r, &LsRemoteProof, "0.0.9")).contains("is not on the remote"));
    r.ls_remote = format!("{h}\trefs/tags/v0.0.9^{{}}\n");
    assert!(red_line(run_step(&w, &r, &LsRemoteProof, "0.0.9"))
        .contains("refs/heads/main is not on the remote"));
}

#[test]
fn ls_remote_proof_does_not_take_a_ref_that_only_looks_alike() {
    let w = World::new();
    let h = w.head();
    let mut r = Scripted::new(&w);
    r.ls_remote = format!("{h}\trefs/heads/main-evil\n{h}\trefs/tags/v0.0.9^{{}}\n");
    assert!(matches!(
        run_step(&w, &r, &LsRemoteProof, "0.0.9"),
        Err(Stop::Red { .. })
    ));
}
