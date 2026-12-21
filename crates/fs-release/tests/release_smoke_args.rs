//! Pattern: none (test). The Windows ZIP is a bare binary without description files, so its start test takes `smoke-args-zip` (default `--version`); the
//! other Windows formats (msi, exe) keep `smoke-args` (a caller may set `--check-shipped` there). The two workflows must keep that split, or a release
//! with `--check-shipped` is red at `windows / smoke` for the zip (starter 0.15.0).

use std::fs;
use std::path::PathBuf;

fn workflow(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../.github/workflows")
        .join(name);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The `args:` line of every smoke step, keyed by its `format:` line.
fn smoke_args(text: &str) -> Vec<(String, String)> {
    let lines: Vec<&str> = text.lines().collect();
    lines
        .iter()
        .enumerate()
        .filter(|(_, l)| {
            l.trim() == "format: zip" || l.trim() == "format: msi" || l.trim() == "format: exe"
        })
        .map(|(i, l)| {
            let args = lines[i + 1..]
                .iter()
                .take(3)
                .find_map(|n| n.trim().strip_prefix("args: "))
                .unwrap_or("")
                .to_owned();
            (l.trim().trim_start_matches("format: ").to_owned(), args)
        })
        .collect()
}

#[test]
fn only_the_zip_smoke_takes_the_zip_arguments() {
    let steps = smoke_args(&workflow("_release-windows.yml"));
    assert_eq!(steps.len(), 3, "zip, msi and exe are smoked: {steps:?}");
    for (format, args) in steps {
        let want = if format == "zip" {
            "${{ inputs.smoke-args-zip }}"
        } else {
            "${{ inputs.smoke-args }}"
        };
        assert_eq!(args, want, "format {format}");
    }
}

#[test]
fn the_zip_arguments_default_to_a_plain_start_and_travel_from_release_yml() {
    for name in ["_release-windows.yml", "release.yml"] {
        let text = workflow(name);
        let line = text
            .lines()
            .find(|l| l.trim_start().starts_with("smoke-args-zip: {"))
            .unwrap_or_else(|| panic!("{name}: input smoke-args-zip"));
        assert!(line.contains("default: \"--version\""), "{name}: {line}");
    }
    let release = workflow("release.yml");
    let windows = release
        .split("_release-windows.yml@")
        .nth(1)
        .expect("windows job");
    assert!(
        windows.contains("smoke-args-zip: ${{ inputs.smoke-args-zip }}"),
        "release.yml passes smoke-args-zip to the windows job"
    );
}
