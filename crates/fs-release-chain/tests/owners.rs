//! Test of the owner boundary: only the two known owners are ours (old and new, exactly), never "any owner".

mod support;

use fs_release_chain::meta::Reach;
use fs_release_chain::owner::{is_ours, is_release_repo, same_repo, CURRENT_ORG, RELEASE_REPO};
use fs_release_chain::preapproved::Preapproved;
use fs_release_chain::Outcome;
use support::flow::all_green;
use support::{git, World};

const NEW: &str = "FreeSynergy-Net";
const OLD: &str = "FreeSynergy";

#[test]
fn only_the_two_known_owners_are_ours() {
    for ok in ["FreeSynergy/fs-x", "FreeSynergy-Net/fs-x"] {
        assert!(is_ours(ok), "{ok}");
    }
    for bad in [
        "Evil/fs-x",
        "freesynergy/fs-x",
        "FreeSynergy-Netx/fs-x",
        "FreeSynergyX/fs-x",
        "FreeSynergy-Net-evil/fs-x",
        "FreeSynergy/",
        "FreeSynergy",
        "",
    ] {
        assert!(!is_ours(bad), "{bad:?}");
    }
}

#[test]
fn the_release_repo_is_fs_tool_release_of_a_known_owner_only() {
    assert!(is_release_repo("FreeSynergy/fs-tool-release"));
    assert!(is_release_repo("FreeSynergy-Net/fs-tool-release"));
    for bad in [
        "FreeSynergy-Net/fs-release",
        "FreeSynergy/fs-release",
        "Evil/fs-tool-release",
        "FreeSynergy-Net/fs-tool-release-evil",
        "FreeSynergy/fs-tasks",
    ] {
        assert!(!is_release_repo(bad), "{bad}");
    }
}

#[test]
fn the_shipped_list_names_the_release_repo_and_no_former_name() {
    let p: Preapproved = toml::from_str(include_str!("../../../.fs/preapproved.toml")).unwrap();
    let own = format!("{CURRENT_ORG}/{RELEASE_REPO}");
    assert!(p.repos.contains(&own), "{own} missing: {:?}", p.repos);
    for former in ["fs-release", "fs-interfaces", "fs-components"] {
        assert!(
            !p.repos.iter().any(|r| r.ends_with(&format!("/{former}"))),
            "former name {former} is still listed"
        );
    }
    for renamed in ["fs-kernel-interfaces", "fs-kernel-components"] {
        let slug = format!("{CURRENT_ORG}/{renamed}");
        assert!(p.repos.contains(&slug), "{slug} missing");
    }
}

#[test]
fn the_same_repo_under_either_known_owner_is_the_same_repo() {
    assert!(same_repo("FreeSynergy/fs-x", "FreeSynergy-Net/fs-x"));
    assert!(same_repo("FreeSynergy-Net/fs-x", "FreeSynergy/fs-x"));
    assert!(same_repo("Org/fs-demo", "Org/fs-demo"));
    assert!(!same_repo("Evil/fs-x", "FreeSynergy-Net/fs-x"));
    assert!(!same_repo("FreeSynergy/fs-x", "Evil/fs-x"));
    assert!(!same_repo("FreeSynergy/fs-x", "FreeSynergy-Net/fs-y"));
}

fn list(repos: &[&str]) -> Preapproved {
    Preapproved {
        repos: repos.iter().map(ToString::to_string).collect(),
        catalog_targets: vec![format!("{NEW}/Catalog")],
        public_ok: "ref".into(),
        verdict_reach: std::collections::BTreeMap::new(),
    }
}

#[test]
fn the_list_holds_for_the_repo_under_either_known_owner_but_not_for_a_third_owner() {
    let p = list(&[&format!("{NEW}/fs-tasks")]);
    for slug in [format!("{NEW}/fs-tasks"), format!("{OLD}/fs-tasks")] {
        assert!(
            p.allows(&slug, &format!("{OLD}/Catalog"), Reach::Public)
                .is_ok(),
            "{slug}"
        );
    }
    for slug in ["Evil/fs-tasks", "FreeSynergy-Netx/fs-tasks"] {
        assert!(
            p.allows(slug, &format!("{NEW}/Catalog"), Reach::Shared)
                .is_err(),
            "{slug}"
        );
    }
    assert!(p
        .allows(&format!("{NEW}/fs-tasks"), "Evil/Catalog", Reach::Public)
        .is_err());
}

#[test]
fn a_release_dir_whose_origin_is_the_release_repo_of_the_new_owner_is_accepted() {
    let w = World::new();
    let sha = w.head();
    w.approve(&sha, "JA");
    all_green(&w, &sha);
    let rel = w.root().join("rel");
    let bare = w.root().join("rel-origin.git");
    let url = format!("https://github.com/{NEW}/fs-tool-release.git");
    git(&rel, &["config", "remote.origin.url", &url]);
    git(
        &rel,
        &["config", &format!("url.{}.insteadOf", bare.display()), &url],
    );
    let o = w.run_names(Reach::Shared, &["approval".to_string()]);
    assert!(
        !matches!(&o, Outcome::Red { line, .. } if line.contains("--release-dir")),
        "the new owner's release repo must be accepted: {}",
        o.line()
    );
}

#[test]
fn the_strict_check_accepts_only_the_current_organisation_and_leaves_is_ours_alone() {
    use fs_release_chain::owner::is_current_org;
    assert!(is_current_org("FreeSynergy-Net/fs-x"));
    for bad in [
        "FreeSynergy/fs-x",
        "Evil/fs-x",
        "freesynergy-net/fs-x",
        "FreeSynergy-Netx/fs-x",
        "FreeSynergy-Net/",
        "",
    ] {
        assert!(!is_current_org(bad), "{bad:?}");
    }
    assert!(
        is_ours("FreeSynergy/fs-x"),
        "older callers keep the old owner"
    );
}
