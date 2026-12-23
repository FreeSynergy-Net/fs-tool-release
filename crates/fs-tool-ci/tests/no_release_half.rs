//! Pattern: none (test). Row S2 of PAPER-tool-split: the CI half never depends on the release half. `cargo tree` of `fs-ci` and of `fs-tool-sys`
//! (all kinds of dependency, every feature) names none of `fs-release`, `fs-release-chain`, `fs-crate-index`, `fs-tool-index-generator`, `fs-tool-index-github`.

use std::path::Path;
use std::process::Command;

const RELEASE_HALF: [&str; 5] = [
    "fs-release",
    "fs-release-chain",
    "fs-crate-index",
    "fs-tool-index-generator",
    "fs-tool-index-github",
];

fn tree(package: &str) -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let o = Command::new(env!("CARGO"))
        .args([
            "tree",
            "--offline",
            "--locked",
            "-e",
            "all",
            "--prefix",
            "none",
            "--all-features",
            "-p",
            package,
        ])
        .current_dir(root)
        .output()
        .expect("cargo tree runs");
    assert!(
        o.status.success(),
        "cargo tree -p {package}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8_lossy(&o.stdout)
        .lines()
        .map(|l| l.split_whitespace().next().unwrap_or("").to_string())
        .collect()
}

#[test]
fn the_ci_half_names_nothing_of_the_release_half() {
    for package in ["fs-tool-ci", "fs-tool-sys"] {
        let names = tree(package);
        for bad in RELEASE_HALF {
            assert!(
                !names.iter().any(|n| n == bad),
                "{package} depends on {bad}"
            );
        }
    }
}

#[test]
fn the_check_can_fail_the_release_half_does_depend_on_the_ci_half() {
    let names = tree("fs-release");
    assert!(
        names.iter().any(|n| n == "fs-tool-ci"),
        "fs-release must depend on fs-tool-ci"
    );
    assert!(names.iter().any(|n| n == "fs-release-chain"));
}
