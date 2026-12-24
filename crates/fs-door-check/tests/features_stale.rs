//! Pattern: none (test). A listed test-only feature that its workspace member does not have is a stale name and red; a package outside the workspace is not judged.

use std::path::Path;

use fs_door_check::{features, Options};

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
    std::fs::write(path, text).expect("write");
}

fn run(root: &Path, conf: &Path) -> fs_door_check::Report {
    features(&Options {
        root: root.to_owned(),
        conf: conf.to_owned(),
        repo: "fixture".into(),
        packages: Vec::new(),
        locked: false,
    })
    .expect("runs")
}

fn list(entries: &[(&str, &str)]) -> String {
    let mut out = String::new();
    for (p, f) in entries {
        out.push_str("[[feature]]\npackage = \"");
        out.push_str(p);
        out.push_str("\"\nfeature = \"");
        out.push_str(f);
        out.push_str("\"\nreason = \"x\"\n");
    }
    out
}

#[test]
fn a_listed_feature_that_the_member_does_not_have_is_a_stale_name_and_red() {
    let dir = tempfile::tempdir().expect("tempdir");
    let ws = dir.path().join("ws");
    write(
        &ws.join("Cargo.toml"),
        "[workspace]\nresolver = \"2\"\nmembers = [\"fs-module\"]\n",
    );
    write(
        &ws.join("fs-module/Cargo.toml"),
        "[package]\nname = \"fs-module\"\nversion = \"0.0.0\"\nedition = \"2021\"\n[features]\nfake = []\n",
    );
    write(&ws.join("fs-module/src/lib.rs"), "");
    let conf = dir.path().join("conf");
    write(
        &conf.join("features.toml"),
        &list(&[("fs-module", "renamed-away"), ("fs-module", "fake")]),
    );
    let report = run(&ws, &conf);
    let stale = report
        .lines
        .iter()
        .filter(|l| l.starts_with("doors RED: ") && l.contains("fs-module/renamed-away"))
        .count();
    assert_eq!((stale, report.red), (1, 1), "{:#?}", report.lines);
    // a package that is not in this workspace is another repo's package: not judged here
    write(
        &conf.join("features.toml"),
        &list(&[("fs-kernel-os", "fake")]),
    );
    assert_eq!(run(&ws, &conf).red, 0);
}

/// The vault and starter lines of the real list: the test-only feature of each is red in `[dependencies]` and green in `[dev-dependencies]`.
#[test]
fn the_testing_feature_of_the_vault_packages_is_dev_only() {
    let central = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../configs/doors");
    for (package, feature) in [
        ("fs-vault", "testing"),
        ("fs-vault-pinentry", "testing"),
        ("fs-vault-service", "testing"),
        ("fs-starter-host", "test-support"),
        ("fs-starter", "test-support"),
        ("fs-kernel-trusted-path", "test-support"),
        ("fs-trusted-path", "test-support"),
    ] {
        let dir = tempfile::tempdir().expect("tempdir");
        let ws = dir.path().join("ws");
        write(
            &ws.join("Cargo.toml"),
            &format!("[workspace]\nresolver = \"2\"\nmembers = [\"{package}\", \"user\"]\n"),
        );
        write(
            &ws.join(package).join("Cargo.toml"),
            &format!("[package]\nname = \"{package}\"\nversion = \"0.0.0\"\nedition = \"2021\"\n[features]\n{feature} = []\n"),
        );
        write(&ws.join(package).join("src/lib.rs"), "");
        let user = |table: &str| {
            format!("[package]\nname = \"user\"\nversion = \"0.0.0\"\nedition = \"2021\"\n[{table}]\n{package} = {{ path = \"../{package}\", features = [\"{feature}\"] }}\n")
        };
        write(&ws.join("user/src/lib.rs"), "");
        write(&ws.join("user/Cargo.toml"), &user("dependencies"));
        assert_eq!(run(&ws, &central).red, 1, "{package} in [dependencies]");
        write(&ws.join("user/Cargo.toml"), &user("dev-dependencies"));
        assert_eq!(run(&ws, &central).red, 0, "{package} in [dev-dependencies]");
    }
}
