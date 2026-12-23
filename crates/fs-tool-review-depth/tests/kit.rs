//! Pattern: Arrange-Act-Assert (the kit rows of the floors of CUT PAPER-review-depth-by-risk: one row per floor).

use fs_tool_allow_list::Listed;
use fs_tool_review_depth::{classify, parse, Change, Class, Proof, Status};

const TOOL: &str = "FreeSynergy-Net/fs-tool-release";
const DATA: &str = r#"
[[class]]
name = "machine"
rows = 0
kinds = ["docs", "checklist", "format", "pins"]
[[class]]
name = "normal"
rows = 1
[[class]]
name = "security"
rows = 2
[kind.docs]
paths = ["*.md", "docs/**", "knowledge/**"]
except = ["CHANGELOG.md", "**/CHANGELOG.md", "README.md"]
[kind.checklist]
paths = ["CHECKLIST.md", "**/CHECKLIST.md"]
[kind.format]
proof = "rustfmt"
[kind.pins]
proof = "pins"
"#;

fn security() -> Listed {
    Listed::parse(
        "[[approval.prefix]]\nname = \"fs-signing-\"\nreason = \"signing\"\n[[approval.repo]]\nname = \"fs-lib-vault\"\nreason = \"vault\"\n",
        "",
    )
}

fn class_of(changes: &[Change], repo: &str) -> Class {
    classify(
        changes,
        &parse(DATA).expect("data"),
        &security(),
        repo,
        TOOL,
    )
    .class
}

fn modified(path: &str) -> Change {
    Change::modified(path)
}

#[test]
fn k1_checklist_and_docs_alone_are_machine_and_need_no_row() {
    let v = classify(
        &[modified("CHECKLIST.md"), modified("docs/guide.md")],
        &parse(DATA).unwrap(),
        &security(),
        "FreeSynergy-Net/fs-lib-a",
        TOOL,
    );
    assert_eq!((v.class, v.rows), (Class::Machine, 0), "{:?}", v.reasons);
}

#[test]
fn k2_an_unknown_file_is_normal_never_machine() {
    assert_eq!(
        class_of(&[modified("src/lib.rs")], "FreeSynergy-Net/fs-lib-a"),
        Class::Normal
    );
    assert_eq!(
        class_of(&[modified("weird.bin")], "FreeSynergy-Net/fs-lib-a"),
        Class::Normal
    );
    // one machine file and one unknown file: the head is the highest
    assert_eq!(
        class_of(
            &[modified("CHECKLIST.md"), modified("weird.bin")],
            "FreeSynergy-Net/fs-lib-a"
        ),
        Class::Normal
    );
}

#[test]
fn k3_the_changelog_and_the_readme_are_normal_text() {
    for path in ["CHANGELOG.md", "crates/x/CHANGELOG.md", "README.md"] {
        assert_eq!(
            class_of(&[modified(path)], "FreeSynergy-Net/fs-lib-a"),
            Class::Normal,
            "{path}"
        );
    }
}

#[test]
fn k4_a_code_or_data_file_in_a_docs_folder_is_never_docs() {
    for path in [
        "docs/script.rs",
        "docs/data.toml",
        "docs/x.json",
        "docs/y.yaml",
    ] {
        assert_eq!(
            class_of(&[modified(path)], "FreeSynergy-Net/fs-lib-a"),
            Class::Normal,
            "{path}"
        );
    }
}

#[test]
fn k5_a_security_name_or_repo_makes_the_head_security() {
    assert_eq!(
        class_of(
            &[modified("crates/fs-signing-x/src/lib.rs")],
            "FreeSynergy-Net/fs-lib-a"
        ),
        Class::Security
    );
    // a listed REPO lists everything in it, even a docs file
    assert_eq!(
        class_of(&[modified("docs/guide.md")], "FreeSynergy-Net/fs-lib-vault"),
        Class::Security
    );
}

#[test]
fn k6_the_classifier_its_data_and_the_steering_files_are_security() {
    for path in [
        "data/review-depth.toml",
        "data/security-list.toml",
        ".fs/release.toml",
        "CLAUDE.md",
        "AGENTS.md",
        ".claude/settings.json",
        ".claude/skills/x/SKILL.md",
        "crates/fs-tool-review-depth/src/classify.rs",
        "crates/fs-gate/src/lib.rs",
    ] {
        assert_eq!(class_of(&[modified(path)], TOOL), Class::Security, "{path}");
    }
    // a workflow of the tool repo is security; the same path in another repo is only normal
    assert_eq!(
        class_of(&[modified(".github/workflows/release.yml")], TOOL),
        Class::Security
    );
    assert_eq!(
        class_of(
            &[modified(".github/workflows/release.yml")],
            "FreeSynergy-Net/fs-lib-a"
        ),
        Class::Normal
    );
}

#[test]
fn k7_a_deleted_test_an_ignore_or_a_continue_on_error_make_the_head_security() {
    for tweak in [
        |c: &mut Change| c.removed_test = true,
        |c: &mut Change| c.added_ignore = true,
        |c: &mut Change| c.added_continue_on_error = true,
    ] {
        let mut c = modified("CHECKLIST.md");
        tweak(&mut c);
        assert_eq!(class_of(&[c], "FreeSynergy-Net/fs-lib-a"), Class::Security);
    }
}

#[test]
fn k8_a_proof_makes_format_and_pins_machine_and_without_a_proof_they_are_normal() {
    let mut fmt = modified("src/lib.rs");
    fmt.proof = Some(Proof::Rustfmt);
    assert_eq!(class_of(&[fmt], "FreeSynergy-Net/fs-lib-a"), Class::Machine);
    let mut pins = modified(".github/workflows/check.yml");
    pins.proof = Some(Proof::Pins);
    assert_eq!(
        class_of(&[pins], "FreeSynergy-Net/fs-lib-a"),
        Class::Machine
    );
    // the same files without the proof the adapter computed
    assert_eq!(
        class_of(&[modified("src/lib.rs")], "FreeSynergy-Net/fs-lib-a"),
        Class::Normal
    );
    // a proof on the wrong kind of change does not count: an added file is not a reformat
    let mut added = modified("src/new.rs");
    added.proof = Some(Proof::Rustfmt);
    added.status = Status::Added;
    assert_eq!(
        class_of(&[added], "FreeSynergy-Net/fs-lib-a"),
        Class::Normal
    );
}

#[test]
fn k9_a_renamed_file_is_a_change_of_its_kind() {
    let mut moved = modified("docs/new-name.md");
    moved.status = Status::Renamed;
    assert_eq!(
        class_of(&[moved], "FreeSynergy-Net/fs-lib-a"),
        Class::Normal
    );
}

#[test]
fn k10_an_empty_diff_is_normal_and_the_data_file_must_name_all_three_classes() {
    assert_eq!(class_of(&[], "FreeSynergy-Net/fs-lib-a"), Class::Normal);
    assert!(parse("[[class]]\nname = \"machine\"\nrows = 0\n").is_err());
    assert!(parse("not toml [").is_err());
    let missing_kind = DATA.replace("[kind.pins]\nproof = \"pins\"\n", "");
    assert!(
        parse(&missing_kind).is_err(),
        "a named kind without its table"
    );
}

#[test]
fn k11_the_real_data_file_parses_and_has_the_agreed_row_counts() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/review-depth.toml"
    ))
    .expect("the data file");
    let data = parse(&text).expect("it parses");
    assert_eq!(
        (
            data.rows("machine"),
            data.rows("normal"),
            data.rows("security")
        ),
        (Some(0), Some(1), Some(2))
    );
}
