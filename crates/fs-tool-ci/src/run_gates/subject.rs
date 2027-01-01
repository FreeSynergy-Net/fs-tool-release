//! Pattern: Value Object (everything the `applies` decisions and the command building read: the flags, the layout of the checkout, the facts read once).
//!
//! The facts are read by `facts.rs` from the checkout; a test builds a subject by hand ([`Subject::fake`]) and assembles the plan of any mode.

use std::collections::BTreeSet;
use std::path::PathBuf;

/// The mode switches of gates.sh (`--like-ci`, `--audit` implies like-ci, `--no-test` implies like-ci, `--library`).
#[allow(clippy::struct_excessive_bools)] // each bool is one independent switch or root file that gates.sh tests on its own
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Flags {
    pub like_ci: bool,
    pub full_audit: bool,
    pub no_test: bool,
    pub library_demanded: bool,
}

/// The files at the root that decide the kind of the run.
#[allow(clippy::struct_excessive_bools)] // each bool is one independent switch or root file that gates.sh tests on its own
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Layout {
    pub cargo_toml: bool,
    pub scaffold_toml: bool,
    pub commands_toml: bool,
    /// `sheet/commands.toml` (a hybrid module repo).
    pub sheet_commands_toml: bool,
    /// `.github/workflows` is a folder.
    pub workflows: bool,
    /// `.github/workflows/lint.yml` is a file.
    pub lint_workflow: bool,
}

/// The result of `gates_rust_files`: no Rust file, some, or the listing failed (never data mode).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RustFiles {
    None,
    Found(String),
    Failed,
}

/// The crates the landing-head runs cover.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LandSelection {
    Workspace,
    Packages(Vec<String>),
    /// No changed crate since the base: every landing run is skipped with this reason.
    Nothing(String),
}

/// The programs the plan asks about (`command -v`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tools {
    pub shellcheck: bool,
    pub actionlint: bool,
    pub rustup: bool,
}

/// One gate run over one checkout.
#[derive(Debug, Clone)]
pub struct Subject {
    pub root: PathBuf,
    /// The `scripts/` folder of the tool (`$here` of gates.sh).
    pub scripts: PathBuf,
    pub flags: Flags,
    pub layout: Layout,
    pub rust_files: RustFiles,
    /// Library mode (no tracked Cargo.lock, no binary target): `--locked` is dropped from cargo calls, steps sources and package-line run.
    pub library: bool,
    /// The selection of the test and clippy steps (`--workspace`, or `-p <crate>` per affected crate).
    pub selection: Vec<String>,
    /// `-E 'not test(=<name>)'` of the one named exception (`FS_GATES_SKIP_TEST`).
    pub skip_test: Vec<String>,
    pub nextest_profile: Option<String>,
    pub also_profile: Option<String>,
    pub land_profiles: Vec<String>,
    pub land_selection: LandSelection,
    /// The nextest profiles the caller defines (`test-gate.sh --defined`), asked for the landing and full audit profiles only.
    pub defined_profiles: BTreeSet<String>,
    pub tools: Tools,
    pub windows_target: Option<String>,
    pub windows_cfg: bool,
    /// `rust-version` of the root Cargo.toml as gates.sh reads it.
    pub msrv: Option<String>,
    /// `floor` of data/msrv.toml of the tool.
    pub msrv_floor: Option<String>,
    /// PATH of the caller before the toolchain pin (the msrv step needs the rustup proxies).
    pub caller_path: String,
    /// The guard snapshots of the start and the end.
    pub snapshot_start: PathBuf,
    pub snapshot_end: PathBuf,
}

/// The test profiles of `--audit`, in the order of `gates_inspection_steps`.
pub const AUDIT_PROFILES: [&str; 5] = ["quick", "security", "picture", "platform", "time"];

/// The clippy lint flags of every gate (`GATES_CLIPPY_TAIL` of `lib_gates_list.sh`).
pub const CLIPPY_TAIL: [&str; 6] = [
    "-D",
    "warnings",
    "-A",
    "deprecated",
    "-W",
    "clippy::pedantic",
];

impl Subject {
    /// True when the Cargo gates do not run: no Cargo.toml at the root and no Rust file anywhere (data or docs-only mode).
    #[must_use]
    pub fn data_mode(&self) -> bool {
        !self.layout.cargo_toml && self.rust_files == RustFiles::None
    }

    /// The tool helper `scripts/<name>`.
    #[must_use]
    pub fn script(&self, name: &str) -> PathBuf {
        self.scripts.join(name)
    }

    /// The root as one argument.
    #[must_use]
    pub fn root_text(&self) -> String {
        self.root.display().to_string()
    }

    /// The msrv the msrv step builds with: the floor when `rust-version` is below it.
    #[must_use]
    pub fn msrv_below_floor(&self) -> bool {
        match (&self.msrv, &self.msrv_floor) {
            (Some(have), Some(floor)) => version_less(have, floor),
            _ => false,
        }
    }

    /// The version the msrv step uses (after the floor rule).
    #[must_use]
    pub fn msrv_effective(&self) -> Option<String> {
        if self.msrv_below_floor() {
            self.msrv_floor.clone()
        } else {
            self.msrv.clone()
        }
    }

    /// A subject with every fact neutral (a Rust workspace with a committed lock, standard mode); tests change what they need.
    #[must_use]
    pub fn fake(root: &str) -> Subject {
        Subject {
            root: PathBuf::from(root),
            scripts: PathBuf::from("/tool/scripts"),
            flags: Flags::default(),
            layout: Layout {
                cargo_toml: true,
                ..Layout::default()
            },
            rust_files: RustFiles::Found("Cargo.toml".into()),
            library: false,
            selection: vec!["--workspace".into()],
            skip_test: Vec::new(),
            nextest_profile: None,
            also_profile: None,
            land_profiles: Vec::new(),
            land_selection: LandSelection::Workspace,
            defined_profiles: BTreeSet::new(),
            tools: Tools::default(),
            windows_target: None,
            windows_cfg: false,
            msrv: None,
            msrv_floor: None,
            caller_path: "/usr/bin".into(),
            snapshot_start: PathBuf::from("/git/gates-guard/snap.1"),
            snapshot_end: PathBuf::from("/git/gates-guard/snap.1.end"),
        }
    }
}

/// `sort -V` order of two dotted versions (numeric per part; a missing part is lower): true when `a` sorts before `b`.
#[must_use]
pub fn version_less(a: &str, b: &str) -> bool {
    let parts = |v: &str| -> Vec<u64> { v.split('.').map(|p| p.parse().unwrap_or(0)).collect() };
    parts(a) < parts(b)
}
