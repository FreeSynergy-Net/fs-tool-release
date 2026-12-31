//! Pattern: Arrange-Act-Assert (the reader of the ONE security list: the org rule comes from `data/security-list.toml`; unreadable or invalid = no rule, never a weaker one).

use fs_release_chain::security_list::parse;

const REAL: &str = include_str!("../../../data/security-list.toml");

#[test]
fn the_shipped_list_gives_an_org_rule_that_admits_a_plain_repo_and_not_a_security_one() {
    let rule = parse(REAL)
        .unwrap()
        .expect("the shipped list has an org rule");
    assert!(rule.covers("FreeSynergy-Net/fs-lib-rank"));
    assert!(
        !rule.covers("FreeSynergy-Net/fs-module-vault"),
        "a security name stays explicit"
    );
    assert!(
        !rule.covers("FreeSynergy-Net/fs-kernel-rpc"),
        "a security prefix stays explicit"
    );
    assert!(
        !rule.covers("FreeSynergy-Net/fs-module-group"),
        "a retired security name stays excluded (a new repo taking the freed name is not covered)"
    );
    assert!(
        !rule.covers("SomeoneElse/fs-lib-rank"),
        "only the current organisation"
    );
}

#[test]
fn a_list_without_an_org_rule_gives_none_so_nothing_is_admitted_by_it() {
    assert!(parse("changed_by = \"Advisor1+Advisor2\"\n")
        .unwrap()
        .is_none());
    assert!(
        parse("").unwrap().is_none(),
        "an empty file: no rule, fail closed"
    );
}

#[test]
fn a_broken_file_or_a_rule_without_two_advisors_is_red() {
    assert!(parse("[org-rule\n").is_err());
    assert!(parse("changed_by = \"Advisor1 only\"\n[org-rule]\nexcept_names = []\n").is_err());
    assert!(parse("changed_by = \"x\"\n[org-rule]\nunknown_key = 1\n").is_err());
}

#[test]
fn the_changed_by_of_the_file_is_the_one_of_the_rule() {
    let rule = parse(
        "changed_by = \"Advisor1+Advisor3 22.12.2026\"\n[org-rule]\nexcept_names = [\"fs-x\"]\n",
    )
    .unwrap()
    .unwrap();
    assert_eq!(rule.changed_by, "Advisor1+Advisor3 22.12.2026");
    assert!(!rule.covers("FreeSynergy-Net/fs-x"));
}

#[test]
fn every_approval_name_is_kept_out_of_the_org_rule_from_the_one_list() {
    // a repo, a crate and a prefix of the [approval] tables, none copied into [org-rule]
    let text = "changed_by = \"Advisor1+Advisor3\"\n\
        [[approval.repo]]\nname = \"fs-format-zip\"\nreason = \"x\"\n\
        [[approval.crate]]\nname = \"fs-components-security\"\nreason = \"x\"\n\
        [[approval.prefix]]\nname = \"fs-signing-\"\nreason = \"x\"\n\
        [org-rule]\nexcept_names = []\nexcept_prefixes = []\n";
    let rule = parse(text).unwrap().expect("an org rule");
    assert!(
        !rule.covers("FreeSynergy-Net/fs-format-zip"),
        "approval.repo"
    );
    assert!(
        !rule.covers("FreeSynergy-Net/fs-components-security"),
        "approval.crate"
    );
    assert!(
        !rule.covers("FreeSynergy-Net/fs-signing-openpgp"),
        "approval.prefix"
    );
    assert!(rule.covers("FreeSynergy-Net/fs-lib-ballot"), "a plain repo");
}

#[test]
fn every_approval_repo_of_the_shipped_list_is_excepted() {
    let rule = parse(REAL).unwrap().expect("an org rule");
    let file: toml::Value = toml::from_str(REAL).unwrap();
    let repos = file["approval"]["repo"].as_array().expect("approval.repo");
    assert!(repos.len() > 40, "the shipped list has its repos");
    for r in repos {
        let name = r["name"].as_str().unwrap();
        assert!(
            !rule.covers(&format!("FreeSynergy-Net/{name}")),
            "{name} is on [approval] but the org rule would admit it"
        );
    }
}

/// Approval names whose repo has no main yet: they may wait for their first landing (the line is added with it and the name leaves this list).
const NO_MAIN_YET: [&str; 10] = [
    "fs-operator-signature",
    "fs-format-fsp",
    "fs-format-zip",
    "fs-format-serverless-workflow",
    "fs-format-workflow-short",
    "fs-format-mime",
    "fs-format-icalendar",
    "fs-format-jscalendar",
    "fs-components-security",
    "fs-display-action",
];

/// Approval repos that HAVE a main and were renamed: (new name, old name). The new name is not preapproved until the user's word is written into
/// `.fs/preapproved.toml`; until then the OLD name must still have its line (the approval of the repo is the user's, the rename keeps its main).
const RENAMED: [(&str, &str); 2] = [
    ("fs-operator-guard", "fs-module-guard"),
    ("fs-module-people", "fs-module-person"),
];

#[test]
fn every_approval_name_with_a_main_has_an_explicit_preapproved_line() {
    let list: toml::Value = toml::from_str(REAL).unwrap();
    let pre: toml::Value = toml::from_str(include_str!("../../../.fs/preapproved.toml")).unwrap();
    let lines: Vec<&str> = pre["repos"]
        .as_array()
        .expect("repos")
        .iter()
        .filter_map(|r| r.as_str())
        .collect();
    for table in ["repo", "crate"] {
        for entry in list["approval"][table].as_array().expect("table") {
            let name = entry["name"].as_str().unwrap();
            let has = lines.contains(&format!("FreeSynergy-Net/{name}").as_str());
            let renamed = RENAMED.iter().any(|(new, old)| {
                *new == name && lines.contains(&format!("FreeSynergy-Net/{old}").as_str())
            });
            let waits = NO_MAIN_YET.contains(&name) || renamed;
            assert!(
                has || waits,
                "{name} is on [approval] and has neither a preapproved line nor a place in NO_MAIN_YET: its next landing would halt"
            );
            assert!(
                !(has && waits),
                "{name} has a line now: remove it from NO_MAIN_YET or RENAMED"
            );
        }
    }
}

#[test]
fn a_renamed_approval_repo_keeps_the_line_of_its_old_name_until_its_own_line_exists() {
    let pre: toml::Value = toml::from_str(include_str!("../../../.fs/preapproved.toml")).unwrap();
    let lines: Vec<&str> = pre["repos"]
        .as_array()
        .expect("repos")
        .iter()
        .filter_map(|r| r.as_str())
        .collect();
    for (new, old) in RENAMED {
        assert!(
            lines.contains(&format!("FreeSynergy-Net/{old}").as_str()),
            "{new} was renamed from {old}, which has no preapproved line any more"
        );
        assert!(
            !lines.contains(&format!("FreeSynergy-Net/{new}").as_str()),
            "{new} has its own line now: remove it from RENAMED"
        );
    }
}

#[test]
fn the_guarded_files_of_the_shipped_list_are_well_formed_and_name_the_withdrawn_folder() {
    let doc: toml::Table = REAL.parse().expect("the shipped list is TOML");
    let files = doc["guarded-file"].as_array().expect("[[guarded-file]]");
    for f in files {
        let (repo, path) = (f["repo"].as_str().unwrap(), f["path"].as_str().unwrap());
        assert!(repo.starts_with("FreeSynergy-Net/") && repo.matches('/').count() == 1);
        assert!(!path.starts_with('/') && !path.contains(".."), "{path}");
        assert_ne!(f["reason"].as_str().unwrap().len(), 0);
    }
    assert!(
        files.iter().any(
            |f| f["repo"].as_str() == Some("FreeSynergy-Net/fs-tool-release")
                && f["path"].as_str() == Some("withdrawn/")
        ),
        "the withdrawn folder of the tool repo is guarded"
    );
    // the reader of the org rule is not disturbed by the new table
    assert!(parse(REAL).unwrap().is_some());
}
