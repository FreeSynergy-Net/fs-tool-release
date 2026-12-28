//! Pattern: Arrange-Act-Assert (an answer of GitHub that is an alarm is RED, exit 1: only a failed `gh` call is "could not ask", exit 3).

mod support_crate;
mod support_origin;
mod support_releases;
mod support_run;

use fs_tool_index_generator::sha256_hex;
use serde_json::json;
use support_crate::crate_bytes;
use support_origin::*;
use support_releases::*;
use support_run::*;

fn run_with(name: &str, set: impl FnOnce(&Fake)) -> fs_tool_index_github::RunError {
    let _serial = serial();
    let sha = sha256_hex(&crate_bytes("fs-lib-a", "0.1.0"));
    let (origin, clone, fake, out) = world(name, &sha);
    set(&fake);
    let old = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("run-old-{name}"));
    let err = fs_tool_index_github::generate_to_folder(
        &reader(&origin, &clone),
        &fake.gh(),
        &fake.dir.join("scratch"),
        &old,
        &out,
        None,
    )
    .expect_err("an alarm");
    assert!(!out.exists(), "nothing is written");
    err
}

#[test]
fn a1_an_org_that_lists_no_repos_is_red_not_could_not_ask() {
    let err = run_with("run-a1", |fake| fake.org(&json!([])));
    assert_eq!(err.word(), "red", "{err}");
    assert!(err.to_string().contains("no repos"), "{err}");
}

#[test]
fn a2_an_org_without_one_release_is_red_not_could_not_ask() {
    let err = run_with("run-a2", |fake| {
        fake.releases(SLUG, &json!([]));
    });
    assert_eq!(err.word(), "red", "{err}");
    assert!(err.to_string().contains("no releases"), "{err}");
}

#[test]
fn a3_a_repo_without_an_id_is_red_not_could_not_ask() {
    let err = run_with("run-a3", |fake| {
        fake.org(&json!([{"full_name": SLUG, "fork": false, "archived": false}]));
    });
    assert_eq!(err.word(), "red", "{err}");
}
