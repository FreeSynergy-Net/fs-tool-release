//! Pattern: Specification (the file of former repo names: it parses strictly, a name stands once, and a former name is trusted only for the
//! numeric repo id the file gives).

use fs_tool_index_generator::{parse_former_names, FormerNames};

const GOOD: &str = r#"
changed_by = "rows of two advisors"
org_id = 5

[[repo]]
slug = "FreeSynergy-Net/fs-new"
former = ["FreeSynergy-Net/fs-old"]
id = 77
renamed = "2026-12-29"
"#;

fn good() -> FormerNames {
    parse_former_names(GOOD).expect("good file")
}

#[test]
fn f1_a_good_file_gives_the_former_names_of_a_repo_with_the_same_id() {
    assert_eq!(
        good().former_of("FreeSynergy-Net/fs-new", 77),
        Ok(vec!["FreeSynergy-Net/fs-old".to_string()])
    );
    assert_eq!(good().org_id, 5);
}

#[test]
fn f2_the_file_id_that_differs_from_the_live_id_trusts_no_former_name() {
    let err = good()
        .former_of("FreeSynergy-Net/fs-new", 78)
        .expect_err("another id");
    assert!(err.contains("77") && err.contains("78"), "{err}");
}

#[test]
fn f3_a_repo_that_was_never_renamed_has_no_former_name() {
    assert_eq!(good().former_of("FreeSynergy-Net/other", 1), Ok(vec![]));
}

#[test]
fn f4_every_floor_of_the_file_is_red_on_its_own() {
    let cases = [
        (
            GOOD.replace("changed_by = \"rows of two advisors\"\n", ""),
            "changed_by",
        ),
        (GOOD.replace("org_id = 5\n", ""), "org_id"),
        (GOOD.replace("id = 77", "id = 0"), "`id`"),
        (GOOD.replace("renamed = \"2026-12-29\"\n", ""), "renamed"),
        (
            GOOD.replace("former = [\"FreeSynergy-Net/fs-old\"]", "former = []"),
            "former",
        ),
        (
            GOOD.replace("FreeSynergy-Net/fs-old", "Other-Org/fs-old"),
            "not a repo of our org",
        ),
        (
            GOOD.replace("FreeSynergy-Net/fs-old", "FreeSynergy-Net/fs-new"),
            "twice",
        ),
        (
            "changed_by = \"x\"\norg_id = 5\n[[repo".to_string(),
            "not valid TOML",
        ),
    ];
    for (text, word) in cases {
        let err = parse_former_names(&text).expect_err(word);
        assert!(err.contains(word), "{word}: {err}");
    }
}

#[test]
fn f5_a_file_without_repos_is_an_empty_list() {
    let none = parse_former_names("changed_by = \"x\"\norg_id = 5\n").expect("empty");
    assert_eq!(
        none,
        FormerNames {
            org_id: 5,
            repos: vec![]
        }
    );
    assert_eq!(none.former_of("FreeSynergy-Net/fs-new", 77), Ok(vec![]));
}
