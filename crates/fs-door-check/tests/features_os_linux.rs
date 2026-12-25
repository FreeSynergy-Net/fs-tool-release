//! Pattern: none (test). The `fake` feature of the Linux OS leaf fs-os-linux is test equipment like the one of fs-kernel-os: only `[dev-dependencies]` may switch it on.

use std::path::Path;

use fs_door_check::{features, Options};

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
    std::fs::write(path, text).expect("write");
}

/// One workspace with the leaf and a member `a` that holds `table` with `dep`; the report lines of the central list.
fn judged(table: &str, dep: &str) -> (usize, Vec<String>) {
    let dir = tempfile::tempdir().expect("tempdir");
    let ws = dir.path().join("ws");
    let head = "[package]\nname = \"NAME\"\nversion = \"0.0.0\"\nedition = \"2021\"\n";
    for (name, rest) in [
        ("fs-os-linux", "[features]\nfake = []\n".to_owned()),
        ("a", format!("[{table}]\n{dep}")),
    ] {
        let text = format!("{}{rest}\n", head.replace("NAME", name));
        write(&ws.join(name).join("Cargo.toml"), &text);
        write(&ws.join(name).join("src/lib.rs"), "");
    }
    write(
        &ws.join("Cargo.toml"),
        "[workspace]\nresolver = \"2\"\nmembers = [\"fs-os-linux\", \"a\"]\n",
    );
    let report = features(&Options {
        root: ws,
        conf: Path::new(env!("CARGO_MANIFEST_DIR")).join("../../configs/doors"),
        repo: "fixture".into(),
        packages: Vec::new(),
        locked: false,
    })
    .expect("runs");
    (report.red, report.lines)
}

const ON: &str = "fs-os-linux = { path = \"../fs-os-linux\", features = [\"fake\"] }";
const PLAIN: &str = "fs-os-linux = { path = \"../fs-os-linux\" }";

#[test]
fn the_fake_feature_of_fs_os_linux_is_for_dev_dependencies_only() {
    for table in ["dependencies", "build-dependencies"] {
        let (red, lines) = judged(table, ON);
        assert!(
            lines
                .iter()
                .any(|l| l.starts_with("doors RED: ") && l.contains("fs-os-linux/fake")),
            "{table}: {lines:#?}"
        );
        assert!(red > 0, "{table}");
    }
    let (red, lines) = judged("dev-dependencies", ON);
    assert_eq!(red, 0, "dev: {lines:#?}");
    let (red, lines) = judged("dependencies", PLAIN);
    assert_eq!(red, 0, "reading half: {lines:#?}");
}
