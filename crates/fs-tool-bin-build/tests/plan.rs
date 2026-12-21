//! Pattern: none (tests of the plan over a real two-crate workspace made in a temp folder).

use fs_tool_bin_build::{plan, rows};

fn workspace() -> tempfile::TempDir {
    let d = tempfile::tempdir().expect("tempdir");
    let w = d.path();
    std::fs::write(
        w.join("Cargo.toml"),
        "[workspace]\nresolver = \"2\"\nmembers = [\"a\", \"b\"]\n",
    )
    .expect("w");
    for (n, file) in [("a", "src/main.rs"), ("b", "src/lib.rs")] {
        std::fs::create_dir_all(w.join(n).join("src")).expect("dir");
        std::fs::write(
            w.join(n).join("Cargo.toml"),
            format!("[package]\nname = \"{n}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        )
        .expect("c");
        std::fs::write(
            w.join(n).join(file),
            if n == "a" { "fn main() {}\n" } else { "" },
        )
        .expect("s");
    }
    d
}

const ROWS: &str = "[[platform]]\nname = \"linux\"\nos = \"linux\"\nrunner = \"r\"\n\n[[platform]]\nname = \"w\"\nos = \"windows\"\nrunner = \"r\"\nskip = [{ crate = \"a\", reason = \"no screen code\" }]\n";

#[test]
fn only_binary_crates_are_planned_alone_without_all_features() {
    let d = workspace();
    let meta = cargo_metadata::MetadataCommand::new()
        .current_dir(d.path())
        .no_deps()
        .exec()
        .expect("meta");
    let all = rows(ROWS).expect("rows");
    let p = plan(&meta, &all[0], true);
    assert_eq!(p.builds.len(), 1);
    assert_eq!(p.builds[0].package, "a");
    assert!(p.builds[0].args.contains(&"--bins".to_owned()));
    assert!(p.builds[0].args.contains(&"--locked".to_owned()));
    assert!(!p.builds[0].args.iter().any(|a| a.contains("all-features")));
}

#[test]
fn a_skip_is_said_with_its_reason() {
    let d = workspace();
    let meta = cargo_metadata::MetadataCommand::new()
        .current_dir(d.path())
        .no_deps()
        .exec()
        .expect("meta");
    let all = rows(ROWS).expect("rows");
    let p = plan(&meta, &all[1], false);
    assert_eq!(p.builds, Vec::<fs_tool_bin_build::Build>::new());
    assert_eq!(
        p.skipped,
        vec![("a".to_owned(), "no screen code".to_owned())]
    );
}
