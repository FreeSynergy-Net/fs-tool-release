//! Test of the owner boundary: only the two known owners are ours (old and new, exactly), never "any owner".
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;

use fs_release_chain::meta::Reach;
use fs_release_chain::preapproved::Preapproved;
use fs_tool_sys::outcome::Outcome;
use fs_tool_sys::owner::{is_ours, is_release_repo, same_repo, CURRENT_ORG, RELEASE_REPO};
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
        org_rule: None,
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
    use fs_tool_sys::owner::is_current_org;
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

mod org_rule {
    use fs_release_chain::org_rule::{admit, OrgRule, RepoFacts};
    use fs_tool_sys::advisors::names_two_advisors;

    fn rule() -> OrgRule {
        OrgRule {
            except_names: vec!["fs-tool-release".into(), "Catalog".into()],
            except_prefixes: vec!["fs-kernel-".into(), "fs-lib-tuf".into()],
            changed_by: "Advisor3+Advisor1 22.12.".into(),
        }
    }

    fn facts(id: u64) -> RepoFacts {
        RepoFacts {
            id,
            archived: false,
            fork: false,
            owner: "FreeSynergy-Net".into(),
        }
    }

    #[test]
    fn the_rule_covers_only_the_exact_current_owner_outside_the_exclusions() {
        let r = rule();
        assert!(r.covers("FreeSynergy-Net/fs-module-picture"));
        for no in [
            "FreeSynergy/fs-module-picture",
            "freesynergy-net/fs-module-picture",
            "Evil/fs-module-picture",
            "FreeSynergy-Net/fs-tool-release",
            "FreeSynergy-Net/Catalog",
            "FreeSynergy-Net/fs-kernel-types",
            "FreeSynergy-Net/fs-lib-tuf-x",
            "FreeSynergy-Net/FS-Kernel-crypto",
            "FreeSynergy-Net/FS-TOOL-RELEASE",
            "FreeSynergy-Net/",
            "",
        ] {
            assert!(!r.covers(no), "{no}");
        }
    }

    #[test]
    fn a_rule_without_two_advisors_is_refused() {
        let mut r = rule();
        r.changed_by = "Advisor3 alone".into();
        assert!(r.validate().is_err());
        assert!(rule().validate().is_ok());
        assert!(names_two_advisors("Advisor1+Advisor2"));
    }

    #[test]
    fn the_org_rule_admits_and_an_explicit_entry_is_named_as_such() {
        let mut p = super::list(&["FreeSynergy-Net/fs-tasks"]);
        p.org_rule = Some(rule());
        assert_eq!(
            p.admitted_by("FreeSynergy-Net/fs-tasks"),
            Some("explicit entry")
        );
        assert_eq!(
            p.admitted_by("FreeSynergy-Net/fs-module-picture"),
            Some("org rule")
        );
        assert_eq!(p.admitted_by("FreeSynergy-Net/fs-kernel-x"), None);
        assert!(p
            .allows(
                "FreeSynergy-Net/fs-module-picture",
                "FreeSynergy-Net/Catalog",
                fs_release_chain::meta::Reach::Public
            )
            .is_ok());
        assert!(p
            .allows(
                "FreeSynergy-Net/fs-kernel-x",
                "FreeSynergy-Net/Catalog",
                fs_release_chain::meta::Reach::Public
            )
            .is_err());
    }

    #[test]
    fn floors_f1_id_is_recorded_once_then_must_match_fork_archived_and_owner_are_refused() {
        let d = tempfile::tempdir().unwrap();
        let rec = d.path().join("x/org-rule-ids.tsv");
        let s = "FreeSynergy-Net/fs-module-picture";
        assert!(admit(&rec, s, &facts(7)).is_ok());
        assert!(admit(&rec, s, &facts(7)).is_ok());
        assert!(
            admit(&rec, s, &facts(8)).is_err(),
            "a changed id is a different repo"
        );
        let mut f = facts(9);
        f.fork = true;
        assert!(admit(&rec, "FreeSynergy-Net/fs-a", &f).is_err());
        let mut f = facts(10);
        f.archived = true;
        assert!(admit(&rec, "FreeSynergy-Net/fs-b", &f).is_err());
        let mut f = facts(11);
        f.owner = "Other".into();
        assert!(admit(&rec, "FreeSynergy-Net/fs-c", &f).is_err());
    }

    #[test]
    fn the_facts_line_parses_and_a_damaged_one_does_not() {
        assert_eq!(
            RepoFacts::parse("42 false false FreeSynergy-Net"),
            Some(facts(42))
        );
        for bad in [
            "",
            "x false false o",
            "1 maybe false o",
            "1 false false",
            "1 false false o extra",
        ] {
            assert!(RepoFacts::parse(bad).is_none(), "{bad:?}");
        }
    }
}
