//! Pattern: Builder (reads the facts of one checkout once and builds the [`Subject`]; the conditions of gates.sh then only read it).
//!
//! Ported: the root layout, `gates_rust_files`, the windows target and cfg, `command -v`, the msrv and its floor (`checkout.rs`). Bridged facts
//! (data/run-gates-bridges.toml): `affected-crates` (`scripts/affected_crates.py`, `selection.rs`) and `profile-defined` (scripts/test-gate.sh --defined).

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use super::checkout::{floor_of, has_windows_cfg, layout, msrv_of, rust_files, windows_target};
use super::environment::Environment;
use super::selection::{diff_selection, land_selection, profile_name_ok};
use super::subject::{Flags, LandSelection, RustFiles, Subject, Tools, AUDIT_PROFILES};

/// What the session hands over: the decided parts of the run.
pub(super) struct Given {
    pub root: PathBuf,
    pub scripts: PathBuf,
    pub flags: Flags,
    pub library: bool,
    pub caller_path: String,
    pub snapshot_start: PathBuf,
    pub snapshot_end: PathBuf,
}

/// A refusal of the whole run: rc and text.
pub(super) type Refusal = (i32, String);

/// `FS_GATES_SKIP_TEST`: only the one named exception of gates-complete; any other value refuses the run.
fn skip_test_of(environment: &Environment) -> Result<Vec<String>, Refusal> {
    let Some(name) = environment.non_empty("FS_GATES_SKIP_TEST") else {
        return Ok(Vec::new());
    };
    if name != "released_changelog_sections_equal_their_tags" {
        return Err((
            2,
            format!("gates FAILED: FS_GATES_SKIP_TEST={name} has no exception entry"),
        ));
    }
    println!("gates: test {name} SKIPPED (FS_GATES_SKIP_TEST, named exception of gates-complete; not green for this test)");
    Ok(vec!["-E".to_string(), format!("not test(={name})")])
}

/// The landing profiles and their selection (only when the test steps run); a bad profile name refuses the run.
fn land_of(
    environment: &Environment,
    given: &Given,
    tests_run: bool,
) -> Result<(Vec<String>, LandSelection), Refusal> {
    let Some(text) = environment
        .non_empty("FS_GATES_LAND_PROFILES")
        .filter(|_| tests_run)
    else {
        return Ok((Vec::new(), LandSelection::Workspace));
    };
    let profiles: Vec<String> = text.split_whitespace().map(str::to_string).collect();
    if let Some(bad) = profiles.iter().find(|p| !profile_name_ok(p)) {
        let shown: String = bad.chars().take(40).collect();
        return Err((
            2,
            format!("gates FAILED: FS_GATES_LAND_PROFILES: bad profile name '{shown}'"),
        ));
    }
    let selection = land_selection(environment, given, &profiles.join(" "));
    Ok((profiles, selection))
}

/// The asked profiles the caller defines (bridge `profile-defined`: `scripts/test-gate.sh --defined <name>`, rc 0 = defined).
fn defined_of(environment: &Environment, given: &Given, asked: Vec<String>) -> BTreeSet<String> {
    let script = given.scripts.join("test-gate.sh").display().to_string();
    asked
        .into_iter()
        .filter(|p| {
            environment
                .capture("bash", &[&script, "--defined", p], &given.root)
                .ok()
        })
        .collect()
}

/// Reads every fact. Err = the whole run is refused (rc 2: a bad `FS_GATES_SKIP_TEST` or landing profile name).
pub(super) fn read(environment: &Environment, given: Given) -> Result<Subject, Refusal> {
    let skip_test = skip_test_of(environment)?;
    let root = given.root.as_path();
    let layout = layout(root);
    let rust_files = if layout.cargo_toml {
        RustFiles::Found("Cargo.toml".into())
    } else {
        rust_files(environment, root)
    };
    let data_mode = !layout.cargo_toml && rust_files == RustFiles::None;
    let flags = given.flags;
    let tests_run = !data_mode && !flags.no_test;
    let selection = if tests_run {
        diff_selection(environment, &given)
    } else {
        vec!["--workspace".to_string()]
    };
    let (land_profiles, land) = land_of(environment, &given, tests_run)?;
    let mut asked = if matches!(land, LandSelection::Nothing(_)) {
        Vec::new()
    } else {
        land_profiles.clone()
    };
    if flags.full_audit && !data_mode {
        asked.extend(AUDIT_PROFILES.iter().map(|p| (*p).to_string()));
    }
    let defined_profiles = defined_of(environment, &given, asked);
    let windows = if flags.like_ci {
        windows_target(environment, root)
    } else {
        None
    };
    let windows_cfg = windows.is_some() && !data_mode && has_windows_cfg(environment, root);
    let manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap_or_default();
    let floor = fs::read_to_string(given.scripts.join("../data/msrv.toml")).unwrap_or_default();
    Ok(Subject {
        tools: Tools {
            shellcheck: environment.find_program("shellcheck").is_some(),
            actionlint: environment.find_program("actionlint").is_some(),
            rustup: environment.find_program("rustup").is_some(),
        },
        nextest_profile: environment.non_empty("FS_GATES_PROFILE"),
        also_profile: environment.non_empty("FS_GATES_ALSO_PROFILE"),
        msrv: if flags.like_ci {
            msrv_of(&manifest)
        } else {
            None
        },
        msrv_floor: if flags.like_ci {
            floor_of(&floor)
        } else {
            None
        },
        root: given.root,
        scripts: given.scripts,
        flags,
        layout,
        rust_files,
        library: given.library,
        selection,
        skip_test,
        land_profiles,
        land_selection: land,
        defined_profiles,
        windows_target: windows,
        windows_cfg,
        caller_path: given.caller_path,
        snapshot_start: given.snapshot_start,
        snapshot_end: given.snapshot_end,
    })
}
