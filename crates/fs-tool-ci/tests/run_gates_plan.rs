//! Pattern: Arrange-Act-Assert (`run-gates`: the plan of gates.sh per mode over a hand-made subject, the commands it builds, the bridge list and its count).

use std::collections::BTreeSet;

use fs_tool_ci::run_gates::bridge::{Bridges, FACT_AND_REPORT_BRIDGES};
use fs_tool_ci::run_gates::plan::{audit_not_run, guard_step, plan};
use fs_tool_ci::run_gates::step::{Action, Applies, Step};
use fs_tool_ci::run_gates::subject::{LandSelection, RustFiles, Subject};

/// The steps that run, in order.
fn running(subject: &Subject) -> Vec<String> {
    plan(subject)
        .iter()
        .filter(|s| s.applies(subject) == Applies::Yes)
        .map(|s| s.name().to_string())
        .collect()
}

fn decision(subject: &Subject, name: &str) -> Applies {
    plan(subject)
        .iter()
        .find(|s| s.name() == name)
        .map_or_else(|| panic!("no step {name}"), |s| s.applies(subject))
}

fn display(subject: &Subject, name: &str) -> String {
    plan(subject)
        .iter()
        .find(|s| s.name() == name)
        .map_or_else(|| panic!("no step {name}"), |s| s.command(subject).display)
}

#[test]
fn p1_standard_mode_of_a_rust_workspace_runs_the_steps_of_gates_sh_in_its_order() {
    let s = Subject::fake("/r");
    let want = [
        "identity",
        "fmt",
        "clippy",
        "test",
        "doctest",
        "cfg-test",
        "cfg-clippy",
        "rust-rules",
        "lock",
        "files",
        "licence",
        "doors",
        "bin-build",
    ];
    assert_eq!(running(&s), want);
    assert_eq!(
        decision(&s, "shellcheck"),
        Applies::no("standard mode (no --like-ci)")
    );
    assert_eq!(display(&s, "fmt"), "cargo fmt --check");
    assert_eq!(
        display(&s, "clippy"),
        "cargo clippy --workspace --all-targets --all-features --locked --keep-going -- -D warnings -A deprecated -W clippy::pedantic"
    );
    assert_eq!(
        display(&s, "identity"),
        "bash /tool/scripts/identity-check /r"
    );
    assert_eq!(
        display(&s, "test"),
        "bash /tool/scripts/test-gate.sh --workspace --all-features --locked"
    );
    assert_eq!(
        display(&s, "rust-rules"),
        "python3 -I /tool/scripts/check_rust_rules.py /r"
    );
    assert_eq!(
        guard_step().command(&s).display,
        "gates_guard_compare /git/gates-guard/snap.1 /git/gates-guard/snap.1.end"
    );
}

#[test]
fn p2_data_and_docs_only_mode_skip_every_cargo_gate() {
    let mut s = Subject::fake("/r");
    s.layout.cargo_toml = false;
    s.layout.commands_toml = true;
    s.rust_files = RustFiles::None;
    assert_eq!(
        running(&s),
        [
            "identity",
            "data-mode",
            "rust-rules",
            "lock",
            "files",
            "commands"
        ]
    );
    assert_eq!(display(&s, "data-mode"), "gates_data_mode_check /r");
    s.layout.commands_toml = false;
    assert_eq!(
        running(&s),
        ["identity", "docs-only", "rust-rules", "lock", "files"]
    );
    // no manifest but Rust files: the kind step runs (and goes red by itself), the Cargo gates still run
    s.rust_files = RustFiles::Found("src/lib.rs".into());
    assert!(running(&s).contains(&"fmt".to_string()));
    assert!(running(&s).contains(&"docs-only".to_string()));
}

#[test]
fn p3_library_mode_adds_sources_and_package_line_and_a_hybrid_adds_commands() {
    let mut s = Subject::fake("/r");
    s.library = true;
    s.layout.sheet_commands_toml = true;
    let names = running(&s);
    let at = |n: &str| names.iter().position(|x| x == n).expect(n);
    assert!(
        at("lock") < at("sources")
            && at("sources") < at("package-line")
            && at("package-line") < at("files")
    );
    assert!(at("files") < at("commands") && at("commands") < at("licence"));
}

#[test]
fn p4_no_test_skips_the_test_steps_with_evidence_and_keeps_clippy() {
    let mut s = Subject::fake("/r");
    s.flags.like_ci = true;
    s.flags.no_test = true;
    s.layout.lint_workflow = true;
    assert_eq!(decision(&s, "test"), Applies::not_run("--no-test"));
    assert_eq!(decision(&s, "doctest"), Applies::not_run("--no-test"));
    assert_eq!(decision(&s, "selftests"), Applies::not_run("--no-test"));
    assert_eq!(decision(&s, "cfg-test"), Applies::no("--no-test"));
    assert_eq!(decision(&s, "clippy"), Applies::Yes);
}

#[test]
fn p5_the_diff_selection_narrows_test_and_clippy_and_the_profiles_reach_test() {
    let mut s = Subject::fake("/r");
    s.selection = ["-p", "a", "-p", "b"].map(str::to_string).to_vec();
    s.nextest_profile = Some("quick".into());
    s.also_profile = Some("security".into());
    s.skip_test = vec!["-E".into(), "not test(=x)".into()];
    assert!(display(&s, "clippy").starts_with("cargo clippy -p a -p b --all-targets"));
    assert_eq!(
        display(&s, "test"),
        "bash /tool/scripts/test-gate.sh --then-profile security --profile quick -p a -p b --all-features --locked -E not test(=x)"
    );
    assert_eq!(
        display(&s, "cfg-test"),
        "bash /tool/scripts/test-cfg-gate.sh test /r -- -p a -p b --all-features --locked -E not test(=x)"
    );
    assert_eq!(display(&s, "fmt"), "cargo fmt --check");
}

#[test]
fn p6_landing_profiles_run_only_when_defined_and_skip_with_evidence() {
    let mut s = Subject::fake("/r");
    s.land_profiles = vec!["picture".into(), "platform".into()];
    s.defined_profiles = BTreeSet::from(["picture".to_string()]);
    s.land_selection = LandSelection::Packages(vec!["a".into()]);
    let names = running(&s);
    let at = |n: &str| names.iter().position(|x| x == n).expect(n);
    assert!(at("cfg-clippy") < at("test-picture") && at("test-picture") < at("rust-rules"));
    assert_eq!(
        decision(&s, "test-platform"),
        Applies::not_run("profile platform not defined in .config/nextest.toml")
    );
    assert_eq!(
        display(&s, "test-picture"),
        "bash /tool/scripts/test-gate.sh --only-profile picture -p a --all-features --locked"
    );
    s.land_selection = LandSelection::Nothing("no changed crate since abc".into());
    assert_eq!(
        decision(&s, "test-picture"),
        Applies::not_run("no changed crate since abc")
    );
}

#[test]
fn p7_like_ci_adds_lint_windows_selftests_and_msrv_with_the_floor() {
    let mut s = Subject::fake("/r");
    s.flags.like_ci = true;
    s.tools.shellcheck = true;
    s.tools.actionlint = true;
    s.tools.rustup = true;
    s.layout.workflows = true;
    s.layout.lint_workflow = true;
    s.windows_target = Some("x86_64-pc-windows-gnu".into());
    s.windows_cfg = true;
    s.msrv = Some("1.90".into());
    s.msrv_floor = Some("1.95".into());
    let names = running(&s);
    let tail: Vec<&str> = names
        .iter()
        .skip_while(|n| *n != "bin-build")
        .map(String::as_str)
        .collect();
    assert_eq!(
        tail,
        [
            "bin-build",
            "shellcheck",
            "actionlint",
            "clippy-windows",
            "selftests",
            "msrv-floor",
            "msrv"
        ]
    );
    assert!(display(&s, "clippy-windows")
        .contains("--keep-going --target x86_64-pc-windows-gnu -- -D warnings"));
    assert_eq!(
        display(&s, "msrv-floor"),
        "bash -c echo \"rust-version 1.90 is below the floor 1.95 (data/msrv.toml): raise it\"; exit 1"
    );
    let msrv = plan(&s)
        .into_iter()
        .find(|x| x.name() == "msrv")
        .expect("msrv")
        .command(&s);
    let Action::Process {
        program,
        arguments,
        environment,
        ..
    } = msrv.action
    else {
        panic!("msrv is a process")
    };
    assert_eq!(
        (program.as_str(), arguments),
        (
            "cargo",
            vec![
                "check".to_string(),
                "--all-targets".into(),
                "--locked".into()
            ]
        )
    );
    assert!(environment.contains(&("RUSTUP_TOOLCHAIN".into(), "1.95".into())));
    assert!(environment.contains(&("PATH".into(), "/usr/bin".into())));
    s.msrv = Some("1.96".into());
    assert_eq!(
        decision(&s, "msrv-floor"),
        Applies::no("rust-version is not below the floor")
    );
}

#[test]
fn p8_the_full_audit_runs_every_defined_profile_and_lists_the_rest() {
    let mut s = Subject::fake("/r");
    s.flags.like_ci = true;
    s.flags.full_audit = true;
    s.defined_profiles = BTreeSet::from(["quick".to_string(), "time".to_string()]);
    let names = running(&s);
    assert_eq!(names[names.len() - 2..], ["test-quick", "test-time"]);
    assert_eq!(
        audit_not_run(&s),
        [
            "test-security|.config/nextest.toml|-|not-run",
            "test-picture|.config/nextest.toml|-|not-run",
            "test-platform|.config/nextest.toml|-|not-run",
            "clippy-windows|-|-|not-run",
            "shellcheck|-|-|not-run",
        ]
    );
    s.flags.full_audit = false;
    assert_eq!(audit_not_run(&s), Vec::<String>::new());
    assert_eq!(
        decision(&s, "test-quick"),
        Applies::no("no full audit (--audit)")
    );
}

#[test]
fn p9_the_bridge_list_is_counted_and_the_plan_uses_exactly_its_ids() {
    let bridges = Bridges::embedded().expect("the bridge list parses");
    assert_eq!(
        bridges.count, 28,
        "the bridge count only shrinks: lower it with the port of a bridge"
    );
    assert_eq!(bridges.list.len(), bridges.count);
    let mut s = Subject::fake("/r");
    s.library = true;
    s.land_profiles = vec!["picture".into()];
    let mut used: BTreeSet<String> = plan(&s)
        .iter()
        .chain(std::iter::once(&(Box::new(guard_step()) as Box<dyn Step>)))
        .filter_map(|step| step.command(&s).bridge)
        .map(str::to_string)
        .collect();
    used.extend(FACT_AND_REPORT_BRIDGES.iter().map(|b| (*b).to_string()));
    let listed: BTreeSet<String> = bridges.list.iter().map(|b| b.id.clone()).collect();
    assert_eq!(used, listed);
    let broken = fs_tool_ci::run_gates::bridge::EMBEDDED.replace("count = 28", "count = 27");
    assert!(Bridges::parse(&broken)
        .expect_err("count differs")
        .contains("count"));
}
