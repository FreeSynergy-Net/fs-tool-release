//! Pattern: Arrange-Act-Assert (the folder `withdrawn/` of the tool repo: the shape of a record, the file name, no other file; the shipped folder passes).

use std::fs;
use std::path::Path;
use std::process::Command;

use fs_release_chain::withdrawn::{append_only, check_record, is_withdrawn, read_dir, FORMAT};

fn record(version: &str, reason: &str) -> String {
    format!("format = \"{FORMAT}\"\nversion = \"{version}\"\nreason = \"{reason}\"\n")
}

#[test]
fn w1_the_shipped_folder_is_well_formed() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../withdrawn");
    let versions = read_dir(&dir).expect("the shipped folder reads");
    for v in &versions {
        assert_eq!(
            check_record(
                &format!("{v}.toml"),
                &fs::read_to_string(dir.join(format!("{v}.toml"))).unwrap()
            )
            .as_deref(),
            Ok(v.as_str())
        );
    }
    assert!(dir.join("README.md").is_file(), "the folder has its README");
}

#[test]
fn w2_a_good_record_names_its_version_and_a_withdrawn_version_is_found() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("README.md"), "x").unwrap();
    fs::write(
        dir.path().join("0.2.1.toml"),
        record("0.2.1", "built from a red commit"),
    )
    .unwrap();
    assert_eq!(read_dir(dir.path()).unwrap(), ["0.2.1"]);
    assert_eq!(is_withdrawn(dir.path(), "0.2.1"), Ok(true));
    assert_eq!(is_withdrawn(dir.path(), "0.2.0"), Ok(false));
}

#[test]
fn w3_every_wrong_shape_is_an_error_never_nothing_withdrawn() {
    let ok = record("1.2.3", "r");
    assert!(check_record("1.2.3.toml", &ok).is_ok());
    for (file, text) in [
        ("v1.2.3.toml", ok.clone()),
        ("1.2.toml", ok.clone()),
        ("01.2.3.toml", ok.clone()),
        ("1.2.3-rc.1.toml", ok.clone()),
        ("1.2.3.txt", ok.clone()),
        ("1.2.3.toml", record("1.2.4", "r")),
        ("1.2.3.toml", record("1.2.3", "")),
        ("1.2.3.toml", record("1.2.3", "a\\nb")),
        ("1.2.3.toml", ok.replace(FORMAT, "fs-tool-withdrawn/2")),
        ("1.2.3.toml", format!("{ok}serial = 1\n")),
        ("1.2.3.toml", "format = \"x\"".to_string()),
    ] {
        assert!(check_record(file, &text).is_err(), "{file}: {text}");
    }
}

#[test]
fn w4_another_file_in_the_folder_and_a_missing_folder_are_errors() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("notes.md"), "x").unwrap();
    assert!(read_dir(dir.path()).is_err());
    assert!(read_dir(&dir.path().join("absent")).is_err());
    assert!(is_withdrawn(&dir.path().join("absent"), "1.0.0").is_err());
}

#[test]
fn w5_the_folder_only_grows_a_removed_or_changed_record_is_refused() {
    assert!(append_only("").is_ok());
    assert!(append_only("A\twithdrawn/1.2.3.toml\nM\twithdrawn/README.md\n").is_ok());
    for bad in [
        "D\twithdrawn/1.2.3.toml",
        "M\twithdrawn/1.2.3.toml",
        "R100\twithdrawn/1.2.3.toml\twithdrawn/1.2.4.toml",
        "D\twithdrawn/README.md",
        "A\twithdrawn/notes.md",
        "garbage",
    ] {
        assert!(append_only(bad).is_err(), "{bad}");
    }
}

/// The head under test against the point where it left main: no record of the folder is removed or changed (the CI clone has the full history).
#[test]
fn w6_this_head_removes_and_changes_no_record_of_main() {
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .args(args)
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output()
            .expect("git runs");
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).expect("utf8")
    };
    let base = git(&["merge-base", "origin/main", "HEAD"]);
    let diff = git(&[
        "diff",
        "--name-status",
        "--no-renames",
        base.trim(),
        "HEAD",
        "--",
        "../../withdrawn/",
    ]);
    assert_eq!(
        append_only(&diff.replace("\t../../", "\t")),
        Ok(()),
        "{diff}"
    );
}

#[cfg(unix)]
#[test]
fn w7_a_link_in_the_folder_is_refused_not_followed() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("target.toml"), record("1.2.3", "r")).unwrap();
    std::os::unix::fs::symlink(
        dir.path().join("target.toml"),
        dir.path().join("1.2.3.toml"),
    )
    .unwrap();
    assert!(read_dir(dir.path()).is_err());
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("1.2.3.toml")).unwrap();
    assert!(read_dir(dir.path()).is_err());
}
