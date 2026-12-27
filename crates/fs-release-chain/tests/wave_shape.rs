//! Test of the wave file shape and its floors: a good file has no finding, and every refusal of the paper is one finding.

use fs_release_chain::wave::{findings, parse};

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

fn good() -> String {
    format!(
        r#"[wave]
name = "registry-switch"
made-at = "2026-12-28T01:00:00Z"
tool-sha = "{SHA}"
org = "FreeSynergy-Net"
repos-in-org = 3
repos-listed = 2
freeze = true
freeze-start = "2026-12-29"
freeze-latest-end = "2027-01-05"
rollback = "revert the switch commits while the old index still serves"

[[string]]
name = "old-index"
kind = "index-line"
pattern = "sparse+https://old.example/"
paths = [".cargo/config.toml"]

[[string]]
name = "tool-uses"
kind = "uses-pin"
pattern = "FreeSynergy-Net/fs-tool-release/"
paths = [".github/workflows/*.yml"]

[[repo]]
name = "fs-a"
main-sha = "{SHA}"
visibility = "public"
archived = false
manifest = true
lock = true
state = "switch"
counts = {{ old-index = 2, tool-uses = 3 }}

[[repo]]
name = "fs-b"
main-sha = "{SHA}"
visibility = "private"
archived = false
manifest = false
lock = false
state = "not-switched"
reason = "no-manifest"
counts = {{ old-index = 0, tool-uses = 1 }}
binary = 4

[[repo]]
name = "fs-c"
main-sha = "{SHA}"
visibility = "public"
archived = true
manifest = true
lock = false
state = "not-switched"
reason = "legacy-archived"
counts = {{ old-index = 1, tool-uses = 0 }}

[totals]
old-index = 3
tool-uses = 4
"#
    )
}

fn found(text: &str) -> Vec<String> {
    findings(&parse(text).expect("parses"))
}

fn changed(from: &str, to: &str) -> Vec<String> {
    let text = good();
    assert!(text.contains(from), "{from}");
    found(&text.replacen(from, to, 1))
}

fn says(list: &[String], word: &str) {
    assert!(list.iter().any(|l| l.contains(word)), "{word}: {list:?}");
}

#[test]
fn a_good_file_has_no_finding() {
    assert_eq!(found(&good()), Vec::<String>::new());
}

#[test]
fn an_unknown_key_or_a_wrong_shape_does_not_parse() {
    assert!(parse(&good().replace("rollback =", "rollbak =")).is_err());
    assert!(parse(&good().replace("[totals]", "[extra]\nx = 1\n[totals]")).is_err());
    assert!(parse(&good().replace("manifest = true\nlock = true", "manifest = true")).is_err());
}

#[test]
fn the_counts_of_the_wave_are_checked_against_the_repos() {
    says(
        &changed("repos-in-org = 3", "repos-in-org = 4"),
        "repos-in-org",
    );
    says(
        &changed("repos-listed = 2", "repos-listed = 3"),
        "repos-listed",
    );
    says(
        &changed("old-index = 3", "old-index = 2"),
        "totals: old-index",
    );
    says(
        &changed("tool-uses = 4", "tool-uses = 4\nstray = 1"),
        "no string of the wave",
    );
    says(
        &changed(
            "counts = { old-index = 2, tool-uses = 3 }",
            "counts = { old-index = 2 }",
        ),
        "counts must hold exactly",
    );
}

#[test]
fn a_freeze_needs_two_dates_in_order() {
    says(
        &changed("freeze-start = \"2026-12-29\"\n", ""),
        "freeze needs",
    );
    says(
        &changed(
            "freeze-latest-end = \"2027-01-05\"",
            "freeze-latest-end = \"2026-12-01\"",
        ),
        "freeze needs",
    );
    says(
        &changed("freeze-start = \"2026-12-29\"", "freeze-start = \"soon\""),
        "freeze needs",
    );
}

#[test]
fn the_reason_of_a_repo_is_computed_from_facts_and_closed() {
    says(
        &changed("reason = \"no-manifest\"", "reason = \"slow\""),
        "closed list",
    );
    says(
        &changed("reason = \"no-manifest\"\n", ""),
        "without a reason",
    );
    says(
        &changed("reason = \"legacy-archived\"", "reason = \"no-manifest\""),
        "no-manifest but a manifest",
    );
    says(
        &changed("archived = true", "archived = false"),
        "not archived",
    );
    says(
        &changed(
            "state = \"switch\"",
            "state = \"switch\"\nreason = \"foreign\"",
        ),
        "has no reason",
    );
    says(
        &changed(
            "manifest = false\nlock = false\nstate = \"not-switched\"\nreason = \"no-manifest\"",
            "manifest = false\nlock = false\nstate = \"switch\"",
        ),
        "switched but no manifest",
    );
}

#[test]
fn a_repo_and_a_string_are_checked_one_by_one() {
    says(
        &changed("visibility = \"public\"", "visibility = \"secret\""),
        "visibility",
    );
    says(
        &changed(&format!("main-sha = \"{SHA}\""), "main-sha = \"ABC\""),
        "main-sha",
    );
    says(
        &changed(&format!("tool-sha = \"{SHA}\""), "tool-sha = \"ABC\""),
        "tool-sha",
    );
    says(
        &changed("name = \"fs-b\"", "name = \"fs-a\""),
        "listed twice",
    );
    says(
        &changed("kind = \"uses-pin\"", "kind = \"anything\""),
        "closed list",
    );
    says(
        &changed(
            "pattern = \"FreeSynergy-Net/fs-tool-release/\"",
            "pattern = \"\"",
        ),
        "must not be empty",
    );
    says(
        &changed("name = \"tool-uses\"\nkind", "name = \"old-index\"\nkind"),
        "listed twice",
    );
    says(
        &changed(
            "rollback = \"revert the switch commits while the old index still serves\"",
            "rollback = \" \"",
        ),
        "rollback",
    );
}

#[test]
fn an_archived_repo_is_never_switched() {
    let text = good().replace(
        "state = \"not-switched\"\nreason = \"legacy-archived\"",
        "state = \"switch\"",
    );
    says(&found(&text), "archived repo is not switched");
}
