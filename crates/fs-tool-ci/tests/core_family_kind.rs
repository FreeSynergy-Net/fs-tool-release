//! Pattern: Arrange-Act-Assert with a mutant per rule (the object kind rule of the family gate: no `chrono` or `uuid`, the model at 0.9.0 or higher, only the value crates of the new families).

use std::fs;

use fs_tool_ci::core_family::{findings, run, CoreFamilyArgs, Data};

const LOCK: &str = "[[package]]\nname = \"fs-object-clock\"\nversion = \"0.1.0\"\n";

fn kind(deps: &str) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let manifest = format!("[package]\nname = \"fs-object-clock\"\nversion = \"0.1.0\"\n{deps}");
    fs::write(d.path().join("Cargo.toml"), manifest).unwrap();
    fs::write(d.path().join("Cargo.lock"), LOCK).unwrap();
    d
}

fn found(deps: &str) -> Vec<String> {
    let d = kind(deps);
    findings(&Data::shipped().unwrap(), d.path(), "fs-object-clock").unwrap()
}

fn rc(deps: &str) -> i32 {
    let d = kind(deps);
    run(&CoreFamilyArgs {
        repo: "fs-object-clock".into(),
        dir: d.path().into(),
    })
}

#[test]
fn the_kind_repos_are_judged_and_a_clean_kind_is_green() {
    let d = Data::shipped().unwrap();
    assert!(d.applies("fs-object-clock") && d.is_kind("fs-object-clock"));
    assert!(!d.is_kind("fs-core-object"));
    let clean = "[dependencies]\nfs-object = \"0.9.0\"\nfs-core-value = \"0.1\"\nfs-core-time = { version = \"0.1\", registry = \"freesynergy\" }\nserde = \"1\"\n";
    assert_eq!(found(clean), Vec::<String>::new());
    assert_eq!(rc(clean), 0);
}

// Mutant 1: the old time and id crates, in every table, under a target and renamed.
#[test]
fn mutant_chrono_or_uuid_as_a_direct_dependency_is_red() {
    for deps in [
        "[dependencies]\nchrono = \"0.4\"\n",
        "[dev-dependencies]\nuuid = { version = \"1\", features = [\"v4\"] }\n",
        "[target.'cfg(unix)'.build-dependencies]\nchrono = \"0.4\"\n",
        "[dependencies]\ntime_old = { package = \"chrono\", version = \"0.4\" }\n",
        "[workspace.dependencies]\nuuid = \"1\"\n",
    ] {
        let f = found(deps);
        assert_eq!(f.len(), 1, "{deps}: {f:?}");
        assert!(f[0].starts_with("object kind: "), "{f:?}");
        assert_eq!(rc(deps), 1, "{deps}");
    }
}

// Mutant 2: the old model, or no lower bound that reaches 0.9.0.
#[test]
fn mutant_the_model_below_0_9_0_or_unbound_is_red() {
    for req in [
        "\"0.8.0\"",
        "\">=0.8\"",
        "\"^0.8.5\"",
        "\"*\"",
        "\"<1\"",
        "{ version = \"0.8.0\" }",
        "{ git = \"https://example.org/fs-object\" }",
        "{ registry = \"freesynergy\" }",
    ] {
        let deps = format!("[dependencies]\nfs-object = {req}\n");
        let f = found(&deps);
        assert_eq!(f.len(), 1, "{req}: {f:?}");
        assert!(f[0].contains("lower bound is at least 0.9.0"), "{f:?}");
    }
}

#[test]
fn the_model_at_0_9_0_or_higher_or_bound_to_the_checkout_is_green() {
    for req in [
        "\"0.9.0\"",
        "\"0.9\"",
        "\"^0.10.2\"",
        "\">=0.9, <0.11\"",
        "{ version = \"1.0.0\", registry = \"freesynergy\" }",
        "{ path = \"../model\" }",
        "{ workspace = true }",
    ] {
        let deps = format!("[dependencies]\nfs-object = {req}\n");
        assert_eq!(found(&deps), Vec::<String>::new(), "{req}");
    }
}

// Mutant 3: a kind on a host or any other crate of the new families.
#[test]
fn mutant_a_kind_on_a_host_or_another_new_crate_is_red() {
    for name in [
        "fs-core-object",
        "fs-core-code",
        "fs-engine-blinc",
        "fs-core-engine",
    ] {
        let deps = format!("[dependencies]\n{name} = \"0.1\"\n");
        let f = found(&deps);
        assert_eq!(f.len(), 1, "{name}: {f:?}");
        assert!(f[0].contains("an object kind may not use"), "{f:?}");
    }
}

// Mutant 4: the old-family deny still applies to a kind repo, and a lock is still needed.
#[test]
fn the_old_families_stay_denied_and_the_other_repos_are_not_judged_by_the_kind_rule() {
    let f = found("[dependencies]\nfs-kernel-rpc = \"0.1\"\n");
    assert_eq!(f, vec!["Cargo.toml: fs-kernel-rpc".to_string()]);
    let d = tempfile::tempdir().unwrap();
    fs::write(
        d.path().join("Cargo.toml"),
        "[package]\nname = \"fs-core-types\"\nversion = \"0.1.0\"\n[dependencies]\nchrono = \"0.4\"\nfs-core-object = \"0.1\"\n",
    )
    .unwrap();
    fs::write(d.path().join("Cargo.lock"), "").unwrap();
    let f = findings(&Data::shipped().unwrap(), d.path(), "fs-core-types").unwrap();
    assert_eq!(f, Vec::<String>::new(), "a core repo is not a kind repo");
}

#[test]
fn mutant_data_a_kind_prefix_no_repo_prefix_covers_or_a_bad_minimum_is_refused() {
    let good = include_str!("../../../data/core-family.toml");
    assert!(Data::parse(good).is_ok());
    for (what, from, to) in [
        (
            "a kind prefix the job would never run for",
            "prefixes = [\"fs-object-\"]",
            "prefixes = [\"fs-other-\"]",
        ),
        (
            "no kind prefix at all",
            "prefixes = [\"fs-object-\"]",
            "prefixes = []",
        ),
        (
            "a minimum that is no version",
            "model_min = \"0.9.0\"",
            "model_min = \"new\"",
        ),
        (
            "an unknown key",
            "model_min = \"0.9.0\"",
            "model_min = \"0.9.0\"\nmodel_max = \"1.0.0\"",
        ),
    ] {
        let bad = good.replacen(from, to, 1);
        assert_ne!(bad, good, "{what}: the mutant changed nothing");
        assert!(Data::parse(&bad).is_err(), "{what} was accepted");
    }
}
