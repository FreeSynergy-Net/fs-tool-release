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
