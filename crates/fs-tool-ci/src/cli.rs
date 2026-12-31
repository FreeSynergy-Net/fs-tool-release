//! Pattern: Facade (command line in, one run out: the commands a caller workflow or an action runs).

use std::path::PathBuf;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "fs-ci",
    version,
    about = "The CI half of the tool: gates, platform checks, pin chain gate, address wave, repo-init, text packs"
)]
struct Cli {
    #[command(subcommand)]
    command: Sub,
}

#[derive(Subcommand)]
enum Sub {
    /// Every `cargo install` / `cargo binstall` / install-action line in `.github/` and `actions/` pins an exact version and uses --locked (rc 1 = a line to fix).
    CheckCiTools {
        /// The checkout to scan.
        #[arg(default_value = ".")]
        dir: PathBuf,
    },
    /// The cancel rule (template K1) in the callers check.yml, windows.yml and semver.yml of a checkout: report, or `--write` (rc 1 = a caller differs).
    CiCancel(crate::ci_cancel::CiCancelArgs),
    /// The platform rows of data/platforms.toml: the matrix of the plan job (`--print-matrix`) and the required check names (`--required-checks [--have FILE]`, rc 1 = they differ).
    Platforms(crate::platforms::PlatformsArgs),
    CheckNeutral(crate::neutral::NeutralArgs),
    PlatformCheck(crate::platform_check::PlatformArgs),
    PlatformAll(crate::platform_all::PlatformAllArgs),
    RepoInit(crate::repo_init::RepoInitArgs),
    /// Chain gate: the code reached through the self-pins (release.yml -> _release-publish.yml -> publish-release ...) equals the code at the start head, except the pins (rc 1 = red, 2 = bad input).
    CheckPinChain(crate::pin_chain::PinChainArgs),
    /// `JA am <SHA>` only with the proof of the runner (cost-log row, run record, byte-equal report); rc 1 = refused (hand-written verdict).
    CheckApproval(crate::approval::cmd::ApprovalArgs),
    /// The source gates: one version and one source per own crate (registry), no git dependency on an own repo in a library, no committed patch onto a neighbour (default mode warn).
    CheckSources(crate::sources::SourcesArgs),
    /// The gate `program-code`: a program repo holds no code (no Rust, no Cargo file); the old stock is held by a list that may only shrink (rc 1 = a finding, 2 = bad input).
    CheckProgramCode(crate::program_code::ProgramCodeArgs),
    /// The gate `repo-graph` of the new core repos: a repo uses repos of a strictly lower layer only (no circle between repos), and a workspace never holds one of its own crates a second time through the registry (rc 1 = a finding, 2 = bad input).
    CheckRepoGraph(crate::repo_graph::RepoGraphArgs),
    /// The gate `english-names`: no German word in file names, step ids, call targets, input keys and Rust item names; the old stock is a baseline that may only shrink (rc 1 = a finding, 2 = bad input).
    CheckEnglishNames(crate::english_names::EnglishNamesArgs),
    /// The gate `crate-names`: a crate name carries a keyword, a bare `fs-<name>` only in a program repo, an old crate name of the name wave is not used again; the old stock is a baseline that may only shrink (rc 1 = a finding, 2 = bad input).
    CheckCrateNames(crate::crate_names::CrateNamesArgs),
    /// The registry-version pins of a checkout: every dependency on a named crate gets the given minimum version, a minimum is never lowered (`--set NAME=VERSION`, `--check` writes nothing; rc 1 = a line would change).
    PinDeps(crate::pin_deps::PinDepsArgs),
    /// The count of retired crate names over the live state (`origin/main`, after a fetch) of every repo of a list: consumers, pointer folders still there, unreadable repos (rc 1 = something remains).
    RetiredCount(crate::retired_count::RetiredCountArgs),
    /// The R5/R6 count of the old crate index URL over the live state (`origin/main`, after a fetch) of every repo of a list: per `Cargo.lock` the lines naming the old index, the total, unreadable repos (rc 0 only at total 0 with every repo read and at least one lock seen; rc 1 = old lines left; rc 2 = bad input or a repo that could not be read).
    OldUrlCount(crate::old_url_count::OldUrlCountArgs),
    /// The wasm32 gate: the listed packages of this repo compile for wasm32-unknown-unknown and hold no OS token outside cfg items; exceptions are counted (rc 1 = a finding, 2 = bad input).
    WasmCheck(crate::wasm_check::WasmCheckArgs),
    /// The family gate of the new core repos: no crate `fs-kernel-*` or `fs-lib-*` in the crate tree (rc 1 = a finding, 2 = bad input).
    CheckCoreFamily(crate::core_family::CoreFamilyArgs),
    /// A crate that is no frontend crate may not depend on one (CLAUDE-2-design section 7): data/frontend-isolation.toml lists the frontend crates.
    CheckFrontendIsolation(crate::isolation::IsolationArgs),
    /// The gate `pointers`: every published row of the rename map for this repo has its generated pointer member, equal to the tool output (`--write` produces it; rc 1 = a finding, 2 = bad input).
    CheckPointers(crate::pointers::PointersArgs),
    /// Architecture tests (CLAUDE.md section 7a) over the sources of a checkout.
    Gate(crate::gate::GateArgs),
    /// The gate run of scripts/gates.sh as a binary: the same steps, conditions, `gate <step>: rc=` and `gates-finding:` lines; old scripts run as counted bridges; `--shadow` compares with gates.sh (rc 1 = a red step, 2 = bad input).
    RunGates(crate::run_gates::RunGatesArgs),
    /// Pack the .mf2 texts of a program: pair check de/en, one catalog per language, the manifest and the date data blob (workflow module-new; the same command locally and in CI).
    PackTexts(crate::texts_pack::TextsPackArgs),
    /// Fold the .mf2 pairs of a module into one file of AS2 text objects (one `fs:Text` per id, all languages inside); the check of pack-texts runs first (CUT-text-objects 3.7).
    TextsFold(crate::texts_fold::TextsFoldArgs),
    /// Owner swap in GitHub addresses: stock, replace, after, caller (workflow address-change).
    Address(crate::address::cmd::AddressArgs),
}

/// Parses the command line, runs it and returns the exit code.
#[must_use]
pub fn main_with(args: Vec<String>) -> i32 {
    let cli = match Cli::try_parse_from(args) {
        Ok(c) => c,
        Err(e) => {
            let _ = e.print();
            return if e.use_stderr() { 2 } else { 0 };
        }
    };
    match cli.command {
        Sub::Address(a) => crate::address::cmd::run(&a),
        Sub::PackTexts(a) => crate::texts_pack::run(&a),
        Sub::TextsFold(a) => crate::texts_fold::run(&a),
        Sub::CheckCiTools { dir } => crate::ci_tools::run(&dir),
        Sub::CiCancel(a) => crate::ci_cancel::run(&a),
        Sub::Platforms(a) => crate::platforms::run(&a),
        Sub::CheckNeutral(a) => crate::neutral::run(&a),
        Sub::PlatformCheck(a) => crate::platform_check::run(&a),
        Sub::PlatformAll(a) => crate::platform_all::run(&a),
        Sub::RepoInit(a) => crate::repo_init::run(&a),
        Sub::CheckPinChain(a) => crate::pin_chain::run(&a),
        Sub::CheckApproval(a) => crate::approval::cmd::run(&a),
        Sub::CheckSources(a) => crate::sources::run(&a),
        Sub::CheckProgramCode(a) => crate::program_code::run(&a),
        Sub::CheckRepoGraph(a) => crate::repo_graph::run(&a),
        Sub::CheckEnglishNames(a) => crate::english_names::run(&a),
        Sub::CheckCrateNames(a) => crate::crate_names::run(&a),
        Sub::PinDeps(a) => crate::pin_deps::run(&a),
        Sub::RetiredCount(a) => crate::retired_count::run(&a),
        Sub::OldUrlCount(a) => crate::old_url_count::run(&a),
        Sub::WasmCheck(a) => crate::wasm_check::run(&a),
        Sub::CheckCoreFamily(a) => crate::core_family::run(&a),
        Sub::CheckFrontendIsolation(a) => crate::isolation::run(&a),
        Sub::CheckPointers(a) => crate::pointers::run(&a),
        Sub::Gate(a) => crate::gate::run(&a),
        Sub::RunGates(a) => crate::run_gates::run(&a),
    }
}
