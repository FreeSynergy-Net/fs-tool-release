//! Pattern: none (test). `check-frontend-isolation`: a backend crate that names a frontend crate is red; the fixture pair (red and green), every table and
//! target, a rename, a frontend crate that depends on a frontend crate (green), a workspace root without a package, a link and a broken manifest.

use fs_tool_ci::isolation::{findings, Data};
use std::fs;
use std::path::Path;

fn put(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

fn manifest(name: &str, deps: &str) -> String {
    format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n\n{deps}\n")
}

fn data() -> Data {
    Data::shipped().unwrap()
}

#[test]
fn the_shipped_list_names_the_compositor_the_engine_and_the_renderers() {
    let d = data();
    for frontend in [
        "fs-core-compositor",
        "fs-core-compositor-x",
        "fs-compositor",
        "fs-compositor-x",
        "fs-engine",
        "fs-engine-bevy",
        "fs-components-mf2",
    ] {
        assert!(d.is_frontend(frontend), "{frontend}");
    }
    for backend in [
        "fs-core-object",
        "fs-module-board",
        "fs-engineer",
        "fs-format-mf2",
        "serde",
    ] {
        assert!(!d.is_frontend(backend), "{backend}");
    }
}

#[test]
fn fixture_pair_red_a_backend_crate_on_a_frontend_crate_green_the_same_crate_without_it() {
    let t = tempfile::tempdir().unwrap();
    put(
        t.path(),
        "red/Cargo.toml",
        &manifest("fs-module-board", "[dependencies]\nfs-engine = \"0.1\"\n"),
    );
    put(
        t.path(),
        "green/Cargo.toml",
        &manifest(
            "fs-module-board",
            "[dependencies]\nfs-core-object = \"0.1\"\n",
        ),
    );
    let red = findings(&data(), &t.path().join("red")).unwrap();
    assert_eq!(
        red,
        ["Cargo.toml: fs-module-board depends on the frontend crate fs-engine"]
    );
    assert_eq!(findings(&data(), &t.path().join("green")).unwrap().len(), 0);
}

#[test]
fn every_table_every_target_and_a_rename_is_seen() {
    let t = tempfile::tempdir().unwrap();
    put(
        t.path(),
        "Cargo.toml",
        &manifest(
            "fs-module-x",
            "[dev-dependencies]\nfs-core-compositor = \"0.1\"\n[build-dependencies]\nfs-engine-bevy = \"0.1\"\n[target.'cfg(unix)'.dependencies]\nfs-components-words = \"0.1\"\n[dependencies]\nok = { package = \"fs-engine-skia\", version = \"0.1\" }\n",
        ),
    );
    let f = findings(&data(), t.path()).unwrap();
    assert_eq!(f.len(), 4, "{f:?}");
    for name in [
        "fs-core-compositor",
        "fs-engine-bevy",
        "fs-components-words",
        "fs-engine-skia",
    ] {
        assert!(
            f.iter()
                .any(|l| l.ends_with(&format!("frontend crate {name}"))),
            "{name}: {f:?}"
        );
    }
}

#[test]
fn a_frontend_crate_may_depend_on_a_frontend_crate_and_on_a_backend_crate() {
    let t = tempfile::tempdir().unwrap();
    put(
        t.path(),
        "Cargo.toml",
        &manifest(
            "fs-core-compositor",
            "[dependencies]\nfs-engine = \"0.1\"\nfs-core-object = \"0.1\"\n",
        ),
    );
    put(
        t.path(),
        "r/Cargo.toml",
        &manifest("fs-engine-bevy", "[dependencies]\nfs-engine = \"0.1\"\n"),
    );
    assert_eq!(findings(&data(), t.path()).unwrap().len(), 0);
}

#[test]
fn a_workspace_root_has_no_crate_of_its_own_and_its_members_are_judged() {
    let t = tempfile::tempdir().unwrap();
    put(
        t.path(),
        "Cargo.toml",
        "[workspace]\nmembers = [\"crates/*\"]\n[workspace.dependencies]\nfs-engine = \"0.1\"\n",
    );
    put(
        t.path(),
        "crates/a/Cargo.toml",
        &manifest(
            "fs-module-a",
            "[dependencies]\nfs-engine = { workspace = true }\n",
        ),
    );
    put(
        t.path(),
        "crates/b/Cargo.toml",
        &manifest("fs-module-b", "[dependencies]\nserde = \"1\"\n"),
    );
    let f = findings(&data(), t.path()).unwrap();
    assert_eq!(
        f,
        ["crates/a/Cargo.toml: fs-module-a depends on the frontend crate fs-engine"]
    );
}

#[test]
fn a_target_folder_is_not_read_and_a_broken_manifest_is_an_error_not_a_pass() {
    let t = tempfile::tempdir().unwrap();
    put(
        t.path(),
        "target/x/Cargo.toml",
        &manifest("fs-module-x", "[dependencies]\nfs-engine = \"0.1\"\n"),
    );
    assert_eq!(findings(&data(), t.path()).unwrap().len(), 0);
    put(t.path(), "Cargo.toml", "[package\nname =");
    assert!(findings(&data(), t.path()).is_err());
}

#[cfg(unix)]
#[test]
fn a_link_is_an_error_because_cargo_follows_it() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "real/Cargo.toml", &manifest("fs-module-x", ""));
    std::os::unix::fs::symlink(t.path().join("real"), t.path().join("link")).unwrap();
    assert!(findings(&data(), t.path()).is_err());
}

#[test]
fn a_workspace_alias_is_resolved_to_the_package_the_root_renames_it_to() {
    let t = tempfile::tempdir().unwrap();
    put(
        t.path(),
        "Cargo.toml",
        "[workspace]\nmembers = [\"crates/*\"]\n[workspace.dependencies]\nui = { package = \"fs-engine\", version = \"0.1\" }\nplain = \"1\"\n",
    );
    put(
        t.path(),
        "crates/a/Cargo.toml",
        &manifest("fs-module-a", "[dependencies]\nui = { workspace = true }\n"),
    );
    put(
        t.path(),
        "crates/b/Cargo.toml",
        &manifest(
            "fs-module-b",
            "[dependencies]\nplain = { workspace = true }\n",
        ),
    );
    let f = findings(&data(), t.path()).unwrap();
    assert_eq!(
        f,
        ["crates/a/Cargo.toml: fs-module-a depends on the frontend crate fs-engine"]
    );
}

#[test]
fn one_alias_in_two_workspace_roots_counts_every_package_it_is_renamed_to() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "one/Cargo.toml", "[workspace]\nmembers = [\"m\"]\n[workspace.dependencies]\nui = { package = \"serde\", version = \"1\" }\n");
    put(t.path(), "two/Cargo.toml", "[workspace]\nmembers = [\"m\"]\n[workspace.dependencies]\nui = { package = \"fs-engine-bevy\", version = \"0.1\" }\n");
    put(
        t.path(),
        "one/m/Cargo.toml",
        &manifest("fs-module-a", "[dependencies]\nui = { workspace = true }\n"),
    );
    let f = findings(&data(), t.path()).unwrap();
    assert_eq!(
        f,
        ["one/m/Cargo.toml: fs-module-a depends on the frontend crate fs-engine-bevy"]
    );
}
