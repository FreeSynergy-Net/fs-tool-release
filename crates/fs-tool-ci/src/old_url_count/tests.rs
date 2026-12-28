//! Pattern: Arrange-Act-Assert (the old-url count over real git repos and a fake `gh`; the live state is `origin/main`).

use std::path::Path;

use super::{run, OldUrlCountArgs};
use crate::retired_count::tests::support::{git, line, repo, scratch, slug};

const OLD: &str = "https://github.com/FreeSynergy-Net/fs-crates";
const DIRTY: &str = "[[package]]\nname = \"a\"\nsource = \"registry+https://github.com/FreeSynergy-Net/fs-crates\"\n[[package]]\nname = \"b\"\nsource = \"registry+https://github.com/FreeSynergy-Net/fs-crates\"\n";
const CLEAN: &str = "version = 3\n";

fn count(base: &Path, lines: &[String], org: &[(&str, bool)]) -> i32 {
    count_skip(base, lines, "", org)
}

fn count_skip(base: &Path, lines: &[String], skip: &str, org: &[(&str, bool)]) -> i32 {
    let skip_file = base.join("skip.tsv");
    std::fs::write(&skip_file, skip).expect("skip");
    let list = base.join("repos.tsv");
    std::fs::write(&list, lines.join("\n")).expect("list");
    let listing: Vec<serde_json::Value> = org
        .iter()
        .map(|(n, a)| serde_json::json!({"full_name": slug(n), "archived": a}))
        .collect();
    std::fs::write(
        base.join("org.json"),
        serde_json::json!([listing]).to_string(),
    )
    .expect("org");
    let gh = base.join("gh");
    std::fs::write(&gh, "#!/bin/sh\ncat \"$(dirname \"$0\")/org.json\"\n").expect("gh");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    }
    run(&OldUrlCountArgs {
        repos: list,
        skip: skip_file,
        old: OLD.into(),
        gh,
        origin_root: Some(base.join("origins")),
    })
}

#[test]
fn u1_a_repo_with_old_lock_lines_is_rc_1_and_a_clean_one_is_rc_0() {
    let base = scratch("oldurl-u1");
    let clean = repo(&base, "fs-clean", &[("Cargo.lock", CLEAN)]);
    let dirty = repo(&base, "fs-dirty", &[("a/Cargo.lock", DIRTY)]);
    assert_eq!(
        count(&base, &[line("fs-clean", &clean)], &[("fs-clean", false)]),
        0
    );
    let both = [line("fs-clean", &clean), line("fs-dirty", &dirty)];
    assert_eq!(
        count(&base, &both, &[("fs-clean", false), ("fs-dirty", false)]),
        1
    );
}

#[test]
fn u2_a_live_repo_without_a_line_an_unknown_line_and_no_lock_at_all_are_rc_2_never_0() {
    let base = scratch("oldurl-u2");
    let clean = repo(&base, "fs-clean", &[("Cargo.lock", CLEAN)]);
    let other = repo(&base, "fs-other", &[("Cargo.lock", CLEAN)]);
    // a live fs-* repo of the org has no line
    assert_eq!(
        count(
            &base,
            &[line("fs-clean", &clean)],
            &[("fs-clean", false), ("fs-other", false)]
        ),
        2
    );
    // a line of a repo that is not in the org listing
    let lines = [line("fs-clean", &clean), line("fs-other", &other)];
    assert_eq!(count(&base, &lines, &[("fs-clean", false)]), 2);
    // a repo without any Cargo.lock: nothing was seen, so no proof of 0
    let nolock = repo(&base, "fs-nolock", &[("README.md", "x\n")]);
    assert_eq!(
        count(
            &base,
            &[line("fs-nolock", &nolock)],
            &[("fs-nolock", false)]
        ),
        2
    );
}

#[test]
fn u3_the_live_state_is_origin_main_not_the_work_tree_and_an_archived_repo_is_left_out() {
    let base = scratch("oldurl-u3");
    let clone = repo(&base, "fs-live", &[("Cargo.lock", CLEAN)]);
    std::fs::write(clone.join("Cargo.lock"), DIRTY).expect("dirty work tree");
    assert_eq!(
        count(&base, &[line("fs-live", &clone)], &[("fs-live", false)]),
        0
    );
    let old = repo(&base, "fs-archived", &[("Cargo.lock", DIRTY)]);
    let lines = [line("fs-live", &clone), line("fs-archived", &old)];
    assert_eq!(
        count(&base, &lines, &[("fs-live", false), ("fs-archived", true)]),
        0
    );
}

const CONFIG_OLD: &str =
    "[registries.freesynergy]\nindex = \"https://github.com/FreeSynergy-Net/fs-crates\"\n";

#[test]
fn u4_a_cargo_config_that_names_the_old_index_counts_even_without_a_lock() {
    let base = scratch("oldurl-u4");
    let lib = repo(&base, "fs-lib", &[(".cargo/config.toml", CONFIG_OLD)]);
    assert_eq!(
        count(&base, &[line("fs-lib", &lib)], &[("fs-lib", false)]),
        1
    );
    let fixed = repo(
        &base,
        "fs-fixed",
        &[(".cargo/config.toml", "[net]\nretry = 2\n")],
    );
    assert_eq!(
        count(&base, &[line("fs-fixed", &fixed)], &[("fs-fixed", false)]),
        0
    );
}

#[test]
fn u5_every_live_org_repo_is_counted_or_skipped_with_a_reason_never_by_a_name_prefix() {
    let base = scratch("oldurl-u5");
    let own = repo(&base, "fs-own", &[("Cargo.lock", CLEAN)]);
    let catalog = repo(&base, "Catalog", &[("Cargo.lock", DIRTY)]);
    let org = [("fs-own", false), ("Catalog", false)];
    // a non-fs repo has no line and no skip: red
    assert_eq!(count(&base, &[line("fs-own", &own)], &org), 2);
    // counted: its old lines show
    assert_eq!(
        count(
            &base,
            &[line("fs-own", &own), line("Catalog", &catalog)],
            &org
        ),
        1
    );
    // skipped with a reason: left out, and said
    let skip = format!("{}\tforeign mirror, no code of ours\n", slug("Catalog"));
    assert_eq!(count_skip(&base, &[line("fs-own", &own)], &skip, &org), 0);
    // a skip line without a reason, in both files, or of a repo that is not in the org: red
    let no_reason = format!("{}\t\n", slug("Catalog"));
    assert_eq!(
        count_skip(&base, &[line("fs-own", &own)], &no_reason, &org),
        2
    );
    let both = format!("{}\twhy\n", slug("fs-own"));
    assert_eq!(
        count_skip(&base, &[line("fs-own", &own)], &both, &[("fs-own", false)]),
        2
    );
    let ghost = format!("{}\twhy\n", slug("fs-ghost"));
    assert_eq!(
        count_skip(&base, &[line("fs-own", &own)], &ghost, &[("fs-own", false)]),
        2
    );
}

#[cfg(unix)]
#[test]
fn u6_a_symlinked_lock_is_red_never_a_zero() {
    let base = scratch("oldurl-u6");
    let clone = repo(&base, "fs-link", &[("real.lock", DIRTY)]);
    let origin = base.join("origins/FreeSynergy-Net/fs-link");
    std::os::unix::fs::symlink("real.lock", origin.join("Cargo.lock")).expect("symlink");
    git(&origin, &["add", "-A"]);
    git(&origin, &["commit", "-q", "-m", "link"]);
    assert_eq!(
        count(&base, &[line("fs-link", &clone)], &[("fs-link", false)]),
        2
    );
}
