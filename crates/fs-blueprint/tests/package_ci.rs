//! The CI of a generated data package: without a `Cargo.toml` the blueprint check (`--drift`) is the CI, with one the gates of fs-release stay.
mod support;
use fs_blueprint::Blueprint;
use support::{generate, FakeCatalog};

const PROBE: &str = include_str!("data/probe/scaffold.toml");

fn workflow(path: &str) -> String {
    let bp = Blueprint::from_toml(PROBE).unwrap();
    generate(&bp, &FakeCatalog)
        .unwrap()
        .into_iter()
        .find(|a| a.path == path)
        .unwrap_or_else(|| panic!("no {path}"))
        .content
}

/// The text of one job of the workflow (from its name up to the next job at the same indent).
fn job<'a>(text: &'a str, name: &str) -> &'a str {
    let start = text
        .find(&format!("\n  {name}:\n"))
        .unwrap_or_else(|| panic!("no job {name}"))
        + 1;
    let first = text[start..]
        .find('\n')
        .map_or(text.len(), |i| start + i + 1);
    let mut end = text.len();
    let mut at = first;
    for line in text[first..].split_inclusive('\n') {
        if line.starts_with("  ") && !line.starts_with("   ") && line.trim_end().ends_with(':') {
            end = at;
            break;
        }
        at += line.len();
    }
    &text[start..end]
}

#[test]
fn a_package_without_cargo_toml_gets_the_blueprint_check_and_no_cargo_gate_in_the_windows_caller() {
    let text = workflow(".github/workflows/windows.yml");
    let kind = job(&text, "kind");
    assert!(kind.contains("[ -f Cargo.toml ]"));
    let package = job(&text, "package");
    assert!(package.contains("needs.kind.outputs.code != 'true'"));
    assert!(package.contains("fs-blueprint\" check") && package.contains("--drift"));
    // the reusable workflow of fs-release runs cargo fmt/clippy/test: not in the package job
    assert!(!package.contains("uses: FreeSynergy-Net/fs-tool-release"));
    let code = job(&text, "windows");
    assert!(code.contains("needs.kind.outputs.code == 'true'"));
}

/// ONE caller for both kinds: the reusable `check.yml` of fs-release has the data mode (release-inputs, plan probe, `--drift`), so the generated caller installs nothing by itself.
#[test]
fn the_check_caller_is_one_call_of_the_reusable_workflow_for_code_and_data_alike() {
    let text = workflow(".github/workflows/check.yml");
    let pin = Blueprint::from_toml(PROBE).unwrap().ci.unwrap().release;
    let pin = pin.as_str();
    assert!(
        text.contains(&format!(
            "uses: FreeSynergy-Net/fs-tool-release/.github/workflows/check.yml@{pin}\n"
        )),
        "{text}"
    );
    assert!(
        !text.contains("cargo install") && !text.contains("kind:"),
        "{text}"
    );
    assert!(
        !text.contains("FreeSynergy/fs-release"),
        "old owner: {text}"
    );
}

/// A newer head of the same ref replaces the queued or running Windows run of the older one (CI jam of 14.12.2026): the caller carries the same concurrency block as the check caller.
#[test]
fn the_windows_caller_cancels_the_older_run_of_the_same_ref() {
    let text = workflow(".github/workflows/windows.yml");
    assert!(
        text.contains("concurrency:\n  group: \"${{ github.workflow }}-${{ github.ref }}\"\n  cancel-in-progress: true"),
        "{text}"
    );
}

#[test]
fn the_windows_package_job_installs_the_command_from_the_pinned_commit() {
    let text = workflow(".github/workflows/windows.yml");
    let package = job(&text, "package");
    let pin = Blueprint::from_toml(PROBE).unwrap().ci.unwrap().release;
    let pin = pin.as_str();
    assert!(
        package.contains(&format!(
            "cargo install --git https://github.com/FreeSynergy-Net/fs-tool-release --rev {pin} --locked"
        )),
        "{package}"
    );
    assert!(package.contains("repository: FreeSynergy-Net/fs-documentation"));
    // The workspace of the tool names crates of the registry `freesynergy`: without the index the install cannot resolve and dies with "could not find `fs-blueprint`" (fs-recipes windows job, 14.12.2026).
    assert!(
        package.contains(
            "CARGO_REGISTRIES_FREESYNERGY_INDEX: https://github.com/FreeSynergy-Net/fs-crates"
        ),
        "{package}"
    );
}

/// Every pin of fs-release in the package CI is the 40-digit SHA of the constant of the generator, on the live org `FreeSynergy-Net`: no tag, no dead org, no literal of its own.
#[test]
fn every_fs_release_pin_in_the_package_ci_is_the_full_sha_on_the_live_org() {
    let pin = Blueprint::from_toml(PROBE).unwrap().ci.unwrap().release;
    let pin = pin.as_str();
    for path in [
        ".github/workflows/check.yml",
        ".github/workflows/windows.yml",
    ] {
        let text = workflow(path);
        let mut seen = 0;
        for line in text
            .lines()
            .filter(|l| l.contains("/fs-release") || l.contains("/fs-tool-release"))
        {
            assert!(
                !line.contains("FreeSynergy/") && !line.contains("--tag"),
                "{path}: dead org or tag: {line}"
            );
            assert!(
                line.contains("FreeSynergy-Net/fs-tool-release"),
                "{path}: {line}"
            );
            let pinned = if let Some((_, rest)) = line.split_once("--rev ") {
                rest.split_whitespace().next()
            } else {
                line.rsplit_once('@').map(|(_, t)| t.trim())
            };
            assert_eq!(pinned, Some(pin), "{path}: {line}");
            assert_eq!(pin.len(), 40);
            seen += 1;
        }
        assert!(seen >= 1, "{path}: only {seen} pins found");
    }
    assert!(!workflow(".github/workflows/windows.yml").contains("FreeSynergy/"));
}
