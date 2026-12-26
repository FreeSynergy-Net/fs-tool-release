//! Pattern: Arrange-Act-Assert with a mutant per rule (the repo graph gate: a repo uses lower layers only, an own crate never comes back through the registry; the list itself cannot hold a circle).

use std::fs;

use fs_tool_ci::repo_graph::{findings, run, Data, RepoGraphArgs};

fn checkout(files: &[(&str, &str)]) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    for (name, text) in files {
        let p = d.path().join(name);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }
    d
}

fn manifest(name: &str, deps: &str) -> String {
    format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n[dependencies]\n{deps}")
}

fn red(repo: &str, files: &[(&str, &str)]) -> Vec<String> {
    let d = checkout(files);
    findings(&Data::shipped().unwrap(), repo, d.path()).unwrap()
}

fn rc(repo: &str, files: &[(&str, &str)]) -> i32 {
    let d = checkout(files);
    run(&RepoGraphArgs {
        repo: repo.into(),
        dir: d.path().into(),
    })
}

#[test]
fn a_repo_uses_a_lower_layer_and_the_lowest_repo_and_its_own_crates() {
    let m = manifest(
        "fs-core-object-model",
        "fs-core-registry = \"0.1\"\nfs-core-value = \"0.1\"\nfs-core-door = \"0.1\"\nfs-core-object-store = { path = \"../store\" }\nserde = \"1\"\n",
    );
    assert_eq!(rc("fs-core-object", &[("model/Cargo.toml", &m)]), 0);
}

// Mutant 1: a use of a HIGHER layer is the circle in the making.
#[test]
fn mutant_a_use_of_a_higher_layer_is_red() {
    let m = manifest("fs-core-door", "fs-core-object = \"0.1\"\n");
    let f = red("fs-core-door", &[("Cargo.toml", &m)]);
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(f[0].contains("strictly lower layer"), "{f:?}");
}

// Mutant 2: two repos of the same layer never use each other (connector and format).
#[test]
fn mutant_a_use_of_the_same_layer_is_red() {
    for (me, other) in [
        ("fs-core-connector", "fs-core-format"),
        ("fs-core-format", "fs-core-connector"),
        ("fs-core-object", "fs-core-module"),
    ] {
        let m = manifest(me, &format!("{other} = \"0.1\"\n"));
        assert_eq!(red(me, &[("Cargo.toml", &m)]).len(), 1, "{me} -> {other}");
    }
}

// Mutant 3: the lowest repo uses nothing above it (the way back up is the circle).
#[test]
fn mutant_the_lowest_repo_using_any_other_repo_is_red() {
    let m = manifest("fs-core-code", "fs-core-connector = \"0.1\"\n");
    assert_eq!(red("fs-core-registry", &[("Cargo.toml", &m)]).len(), 1);
}

// Mutant 4: an engine reaching past the engine host.
#[test]
fn mutant_an_engine_using_another_repo_than_the_engine_host_is_red() {
    let m = manifest(
        "fs-engine-blinc",
        "fs-core-object = \"0.1\"\nfs-core-engine = \"0.1\"\n",
    );
    let f = red("fs-engine-blinc", &[("Cargo.toml", &m)]);
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(f[0].contains("listed repos only"), "{f:?}");
}

// Mutant 5: a rename hides the crate behind another key, and a target table hides it from the plain tables.
#[test]
fn mutant_a_rename_or_a_target_table_does_not_hide_a_use() {
    let renamed = manifest(
        "fs-core-door",
        "x = { package = \"fs-core-object\", version = \"0.1\" }\n",
    );
    assert_eq!(red("fs-core-door", &[("Cargo.toml", &renamed)]).len(), 1);
    let target = "[package]\nname = \"fs-core-door\"\nversion = \"0.1.0\"\n[target.'cfg(unix)'.dev-dependencies]\nfs-core-object = \"0.1\"\n";
    assert_eq!(red("fs-core-door", &[("Cargo.toml", target)]).len(), 1);
    let ws = "[workspace]\nmembers = []\n[workspace.dependencies]\nfs-core-object = \"0.1\"\n";
    assert_eq!(red("fs-core-door", &[("Cargo.toml", ws)]).len(), 1);
}

// Mutant 6: a crate of the new family that no repo owns (the list is the one place).
#[test]
fn mutant_a_family_crate_without_a_repo_is_red_and_an_unlisted_repo_too() {
    let m = manifest("fs-core-object", "fs-core-host = \"0.1\"\n");
    let f = red("fs-core-object", &[("Cargo.toml", &m)]);
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(f[0].contains("no repo of the list owns it"), "{f:?}");
    let g = red(
        "fs-core-host",
        &[("Cargo.toml", &manifest("fs-core-host", ""))],
    );
    assert_eq!(g.len(), 1, "{g:?}");
    assert!(g[0].contains("not in the repo list"), "{g:?}");
}

// Mutant 7: an own crate named without a path is fetched from the registry a second time.
#[test]
fn mutant_an_own_crate_without_a_path_is_red() {
    let a = manifest("fs-core-object-model", "");
    let b = manifest("fs-core-object-store", "fs-core-object-model = \"0.1\"\n");
    let f = red(
        "fs-core-object",
        &[("model/Cargo.toml", &a), ("store/Cargo.toml", &b)],
    );
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(f[0].contains("without a path"), "{f:?}");
    let ws = "[workspace]\nmembers = [\"model\"]\n[workspace.dependencies]\nfs-core-object-model = \"0.1\"\n";
    assert_eq!(
        red(
            "fs-core-object",
            &[("model/Cargo.toml", &a), ("Cargo.toml", ws)]
        )
        .len(),
        1
    );
}

#[test]
fn an_own_crate_by_path_or_by_the_workspace_is_green() {
    let a = manifest("fs-core-object-model", "");
    let b = manifest(
        "fs-core-object-store",
        "fs-core-object-model = { path = \"../model\" }\n",
    );
    let c = manifest(
        "fs-core-object-host",
        "fs-core-object-model = { workspace = true }\n",
    );
    let ws = "[workspace]\nmembers = [\"model\"]\n[workspace.dependencies]\nfs-core-object-model = { path = \"model\" }\n";
    let files = [
        ("model/Cargo.toml", a.as_str()),
        ("store/Cargo.toml", b.as_str()),
        ("host/Cargo.toml", c.as_str()),
        ("Cargo.toml", ws),
    ];
    assert_eq!(red("fs-core-object", &files), Vec::<String>::new());
}

// Mutant 8: the lock holds an own crate from a source (a foreign crate depends back on it).
#[test]
fn mutant_an_own_crate_in_the_lock_from_a_source_is_red() {
    let a = manifest("fs-core-object-model", "");
    let lock = "[[package]]\nname = \"fs-core-object-model\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"fs-core-object-model\"\nversion = \"0.1.0\"\nsource = \"registry+https://example.org/index\"\n";
    let f = red(
        "fs-core-object",
        &[("Cargo.toml", &a), ("Cargo.lock", lock)],
    );
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(f[0].contains("a second time from a source"), "{f:?}");
    let ok = "[[package]]\nname = \"fs-core-object-model\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"serde\"\nversion = \"1.0.0\"\nsource = \"registry+https://example.org/index\"\n";
    assert_eq!(
        red("fs-core-object", &[("Cargo.toml", &a), ("Cargo.lock", ok)]),
        Vec::<String>::new()
    );
}

#[test]
fn a_repo_that_is_not_of_the_new_core_is_not_judged_and_bad_input_is_rc_two() {
    assert_eq!(rc("fs-module-person", &[("Cargo.toml", "garbage = [")]), 0);
    assert_eq!(rc("fs-core-object", &[("Cargo.toml", "garbage = [")]), 2);
}
