//! Pattern: Arrange-Act-Assert (the kit rows of the floors, part 2: row floors, text-only docs, any depth, any repo, renames, the tool repo).

mod support;

use fs_tool_review_depth::{parse, Class, Proof, Status};
use support::*;

#[test]
fn k12_a_data_file_can_ask_for_more_rows_never_for_fewer() {
    let weak = DATA.replace(
        "name = \"security\"\nrows = 2",
        "name = \"security\"\nrows = 0",
    );
    assert!(
        parse(&weak).unwrap_err().contains("at least 2"),
        "security = 0"
    );
    let weak = DATA.replace("name = \"normal\"\nrows = 1", "name = \"normal\"\nrows = 0");
    assert!(parse(&weak).is_err(), "normal = 0");
    let more = DATA.replace(
        "name = \"security\"\nrows = 2",
        "name = \"security\"\nrows = 3",
    );
    assert_eq!(parse(&more).unwrap().rows("security"), Some(3));
}

#[test]
fn k13_docs_are_text_only_a_script_a_picture_or_a_binary_under_docs_is_normal() {
    for path in [
        "docs/x.sh",
        "docs/y.py",
        "docs/z.js",
        "docs/p.png",
        "knowledge/a.mf2b",
        "docs/noext",
    ] {
        assert_eq!(
            class_of(&[modified(path)], "FreeSynergy-Net/fs-lib-a"),
            Class::Normal,
            "{path}"
        );
    }
    assert_eq!(
        class_of(
            &[modified("docs/deep/guide.md")],
            "FreeSynergy-Net/fs-lib-a"
        ),
        Class::Machine
    );
}

#[test]
fn k14_the_steering_files_are_security_at_any_depth() {
    for path in [
        "crates/x/CLAUDE.md",
        "sub/AGENTS.md",
        "crates/x/.claude/skills/a/SKILL.md",
        "deep/er/.claude/settings.json",
    ] {
        assert_eq!(
            class_of(&[modified(path)], "FreeSynergy-Net/fs-lib-a"),
            Class::Security,
            "{path}"
        );
    }
}

#[test]
fn k15_github_of_any_repo_is_security() {
    for path in [
        ".github/workflows/check.yml",
        ".github/actions/x/action.yml",
        "sub/.github/dependabot.yml",
    ] {
        assert_eq!(
            class_of(&[modified(path)], "FreeSynergy-Net/fs-lib-a"),
            Class::Security,
            "{path}"
        );
    }
}

#[test]
fn k16_a_double_star_name_matches_only_at_a_part_boundary() {
    assert_eq!(
        class_of(
            &[modified("docs/NOTCHECKLIST.md")],
            "FreeSynergy-Net/fs-lib-a"
        ),
        Class::Machine,
        "a docs file anyway"
    );
    // the checklist kind alone must not take NOTCHECKLIST.md outside docs/
    assert_eq!(
        class_of(
            &[modified("src/NOTCHECKLIST.md")],
            "FreeSynergy-Net/fs-lib-a"
        ),
        Class::Normal
    );
    assert_eq!(
        class_of(
            &[modified("src/sub/CHECKLIST.md")],
            "FreeSynergy-Net/fs-lib-a"
        ),
        Class::Machine
    );
    assert_eq!(
        class_of(&[modified("CHECKLIST.md")], "FreeSynergy-Net/fs-lib-a"),
        Class::Machine
    );
}

#[test]
fn k17_in_the_tool_repo_everything_outside_text_checklist_and_proofs_is_security() {
    for path in [
        "crates/fs-release-chain/src/approval.rs",
        "crates/fs-release/src/lib.rs",
        "scripts/pin-refs.sh",
        "scripts/light-gate.sh",
        "data/preapproved.toml",
        "workflows/run/rules.yaml",
        "Cargo.toml",
    ] {
        assert_eq!(class_of(&[modified(path)], TOOL), Class::Security, "{path}");
    }
    // the same code in another repo is normal; text and checklists stay machine in the tool repo too
    assert_eq!(
        class_of(
            &[modified("crates/x/src/lib.rs")],
            "FreeSynergy-Net/fs-lib-a"
        ),
        Class::Normal
    );
    assert_eq!(
        class_of(
            &[
                modified("CHECKLIST.md"),
                modified("docs/a.md"),
                modified("knowledge/b.txt")
            ],
            TOOL
        ),
        Class::Machine
    );
}

#[test]
fn k18_a_pins_proof_lets_a_github_file_through_and_without_it_it_is_security() {
    let mut pins = modified(".github/workflows/check.yml");
    pins.proof = Some(Proof::Pins);
    assert_eq!(
        class_of(&[pins.clone()], "FreeSynergy-Net/fs-lib-a"),
        Class::Machine
    );
    assert_eq!(
        class_of(
            &[modified(".github/workflows/check.yml")],
            "FreeSynergy-Net/fs-lib-a"
        ),
        Class::Security
    );
    // a pins proof on an ADDED or renamed workflow is not the pins kind
    pins.status = Status::Added;
    assert_eq!(
        class_of(&[pins], "FreeSynergy-Net/fs-lib-a"),
        Class::Security
    );
}

#[test]
fn k19_a_rename_is_checked_on_the_old_path_too() {
    let mut moved = modified("docs/security-list-notes.md");
    moved.status = Status::Renamed;
    moved.old_path = Some("data/security-list.toml".to_string());
    assert_eq!(
        class_of(&[moved], "FreeSynergy-Net/fs-lib-a"),
        Class::Security
    );
    let mut plain = modified("docs/b.md");
    plain.status = Status::Renamed;
    plain.old_path = Some("docs/a.md".to_string());
    assert_eq!(
        class_of(&[plain], "FreeSynergy-Net/fs-lib-a"),
        Class::Normal
    );
}

#[test]
fn k20_build_scripts_toolchains_cargo_config_and_deny_are_security_in_any_repo() {
    for path in [
        "build.rs",
        "crates/x/build.rs",
        "rust-toolchain.toml",
        "rust-toolchain",
        "deny.toml",
        "crates/x/deny.toml",
        ".cargo/config.toml",
        "sub/.cargo/config.toml",
    ] {
        assert_eq!(
            class_of(&[modified(path)], "FreeSynergy-Net/fs-lib-a"),
            Class::Security,
            "{path}"
        );
    }
}

#[test]
fn k21_the_tool_repo_is_compared_without_regard_to_case() {
    assert_eq!(
        class_of(
            &[modified("crates/fs-release-chain/src/lib.rs")],
            "freesynergy-net/FS-TOOL-RELEASE"
        ),
        Class::Security
    );
}

#[test]
fn k22_the_order_text_of_the_agents_is_security_in_the_tool_repo_only() {
    assert_eq!(
        class_of(&[modified("docs/prompt-template.md")], TOOL),
        Class::Security
    );
    // another docs file of the tool repo stays text (machine), and the same name in another repo is just docs
    assert_eq!(class_of(&[modified("docs/other.md")], TOOL), Class::Machine);
    assert_eq!(
        class_of(
            &[modified("docs/prompt-template.md")],
            "FreeSynergy-Net/fs-lib-a"
        ),
        Class::Machine
    );
}

#[test]
fn k23_a_forged_pins_proof_does_not_free_a_cargo_or_claude_file() {
    for path in [
        ".cargo/config.toml",
        "sub/.cargo/config.toml",
        ".claude/settings.json",
        "sub/.github/workflows/x.yml",
    ] {
        let mut forged = modified(path);
        forged.proof = Some(Proof::Pins);
        assert_eq!(
            class_of(&[forged], "FreeSynergy-Net/fs-lib-a"),
            Class::Security,
            "{path}"
        );
    }
}

#[test]
fn k23_every_repo_of_the_tool_list_is_a_tool_repo_and_no_other_is() {
    let tools = ["FreeSynergy-Net/fs-tool-ci", TOOL];
    let change = [modified("crates/fs-gate/src/lib.rs")];
    for repo in [
        "FreeSynergy-Net/fs-tool-ci",
        "freesynergy-net/FS-TOOL-RELEASE",
    ] {
        assert_eq!(class_in(&change, repo, &tools), Class::Security, "{repo}");
    }
    assert_eq!(
        class_in(
            &[modified("src/lib.rs")],
            "FreeSynergy-Net/fs-lib-a",
            &tools
        ),
        Class::Normal
    );
    assert_eq!(
        class_in(
            &[modified("src/lib.rs")],
            "FreeSynergy-Net/fs-tool-ci",
            &[TOOL]
        ),
        Class::Normal
    );
}
