//! Pattern: Arrange-Act-Assert (the reader of the ONE security list: the org rule comes from `data/security-list.toml`; unreadable or invalid = no rule, never a weaker one).

use fs_release_chain::security_list::parse;

const REAL: &str = include_str!("../../../data/security-list.toml");

#[test]
fn the_shipped_list_gives_an_org_rule_that_admits_a_plain_repo_and_not_a_security_one() {
    let rule = parse(REAL)
        .unwrap()
        .expect("the shipped list has an org rule");
    assert!(rule.covers("FreeSynergy-Net/fs-lib-ballot"));
    assert!(
        !rule.covers("FreeSynergy-Net/fs-module-vault"),
        "a security name stays explicit"
    );
    assert!(
        !rule.covers("FreeSynergy-Net/fs-kernel-rpc"),
        "a security prefix stays explicit"
    );
    assert!(
        !rule.covers("SomeoneElse/fs-lib-ballot"),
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
