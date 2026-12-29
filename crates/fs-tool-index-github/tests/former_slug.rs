//! Pattern: Specification (the attestation of a renamed repo: the certificate may name the former slug only when the file lists it for this repo,
//! the repo id is the live one, the owner is our org, and the source repo, the run and the release caller all name the SAME slug).

#[allow(dead_code)]
mod support_attestation;

use fs_tool_index_github::{check_result, Expect};
use serde_json::{json, Value};
use support_attestation::*;

const FORMER: &str = "FreeSynergy-Net/fs-lib-old";
const ORG: u64 = 4242;

fn expect_with_former() -> Expect {
    let mut e = expect();
    e.former_slugs = vec![FORMER.to_string()];
    e.org_id = ORG;
    e
}

/// The good entry as it looked before the rename: all three names are the former slug and the owner is the org.
fn old_entry() -> Value {
    let mut v = entry();
    let cert = &mut v["verificationResult"]["signature"]["certificate"];
    cert["sourceRepositoryURI"] = json!(format!("https://github.com/{FORMER}"));
    cert["runInvocationURI"] = json!(format!(
        "https://github.com/{FORMER}/actions/runs/9/attempts/1"
    ));
    cert["buildConfigURI"] = json!(format!(
        "https://github.com/{FORMER}/.github/workflows/release.yml@refs/tags/v0.1.0"
    ));
    cert["sourceRepositoryOwnerIdentifier"] = json!(ORG.to_string());
    v
}

fn run_old(entries: &[Value], expect: &Expect) -> Result<fs_tool_index_github::Checked, String> {
    check_result(&Value::Array(entries.to_vec()).to_string(), expect)
}

fn set(v: &mut Value, key: &str, value: Value) {
    v["verificationResult"]["signature"]["certificate"][key] = value;
}

#[test]
fn q1_the_former_slug_with_the_same_id_is_green() {
    let checked = run_old(&[old_entry()], &expect_with_former()).expect("green");
    assert_eq!(checked.time, TIME);
    assert!(checked.run_uri.contains(FORMER));
}

#[test]
fn q2_the_former_slug_with_another_repo_id_is_red() {
    let mut v = old_entry();
    set(&mut v, "sourceRepositoryIdentifier", json!("78"));
    let err = run_old(&[v], &expect_with_former()).expect_err("another id");
    assert!(err.contains("repo id"), "{err}");
}

#[test]
fn q3_the_current_slug_stays_green_with_a_former_list() {
    assert!(run_old(&[entry()], &expect_with_former()).is_ok());
}

#[test]
fn q4_a_mix_of_former_and_current_slugs_is_red() {
    let mut run_current = old_entry();
    set(&mut run_current, "runInvocationURI", json!(RUN));
    assert!(run_old(&[run_current], &expect_with_former()).is_err());
    let mut build_current = old_entry();
    set(
        &mut build_current,
        "buildConfigURI",
        json!("https://github.com/FreeSynergy-Net/fs-lib-a/.github/workflows/release.yml@refs/tags/v0.1.0"),
    );
    assert!(run_old(&[build_current], &expect_with_former()).is_err());
}

#[test]
fn q5_a_slug_that_the_file_does_not_list_is_red() {
    let err = run_old(&[old_entry()], &expect()).expect_err("no former list");
    assert!(err.contains("the source repo is"), "{err}");
    let mut other = old_entry();
    set(
        &mut other,
        "sourceRepositoryURI",
        json!("https://github.com/FreeSynergy-Net/fs-lib-other"),
    );
    assert!(run_old(&[other], &expect_with_former()).is_err());
}

#[test]
fn q6_a_former_slug_of_another_owner_is_red() {
    let mut v = old_entry();
    set(&mut v, "sourceRepositoryOwnerIdentifier", json!("1"));
    let err = run_old(&[v], &expect_with_former()).expect_err("another owner");
    assert!(err.contains("org id"), "{err}");
    let mut none = old_entry();
    none["verificationResult"]["signature"]["certificate"]
        .as_object_mut()
        .expect("certificate")
        .remove("sourceRepositoryOwnerIdentifier");
    assert!(run_old(&[none], &expect_with_former()).is_err());
}
