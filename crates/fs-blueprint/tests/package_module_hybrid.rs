#![cfg(target_os = "linux")]
//! Module data mode, HYBRID repo: `package module REPO --binary FILE` packs `sheet/` (catalog generated from `sheet/commands.toml`), the built service and the licences of the repo root into one arch package.
mod common;
use common::{cli, have_rpm, rpm, scratch};

const SHEET: &str = "module = \"demo\"\ncontract = \"demo\"\ncontract_version = \"0.1.0\"\nscope = \"own-contract\"\nform_source_level = 2\nprovides = []\ncommands = []\nhost = \">= 0.3\"\n";
const META: &str = "<component><releases><release version=\"0.0.4\"/></releases></component>";

fn repo(name: &str) -> std::path::PathBuf {
    let d = scratch(name);
    std::fs::create_dir_all(d.join("sheet/catalog")).unwrap();
    std::fs::create_dir_all(d.join("crates/fs-demo/src")).unwrap();
    for (f, t) in [
        ("Cargo.toml", "[workspace]\nmembers = [\"crates/fs-demo\"]\n[workspace.package]\nversion = \"0.0.4\"\n"),
        ("crates/fs-demo/Cargo.toml", "[package]\nname = \"fs-demo\"\n"),
        ("crates/fs-demo/src/lib.rs", "//! natives\n"),
        ("sheet/commands.toml", SHEET),
        ("sheet/metainfo.xml", META),
        ("sheet/catalog/forms.json", "{}"),
        ("sheet/catalog/settings.toml", "version = \"0.1\"\nsetting = []\n"),
        ("LICENSE-MIT", "MIT"),
        ("LICENSE-APACHE", "Apache"),
        ("service", "\u{7f}ELF"),
    ] {
        std::fs::write(d.join(f), t).unwrap();
    }
    d
}

#[test]
fn a_hybrid_repo_packs_the_service_the_generated_catalog_and_the_root_licences() {
    if !have_rpm() {
        return;
    }
    let d = repo("hyb-pack");
    let out = scratch("hyb-pack-out");
    let (code, o, e) = cli(&[
        "package",
        "module",
        d.to_str().unwrap(),
        "--name",
        "demo",
        "--pkg-version",
        "0.0.4",
        "--binary",
        d.join("service").to_str().unwrap(),
        "--arch",
        "x86_64",
        "--out",
        out.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{o}{e}");
    let list = rpm(&["-qpl"], &out.join("fs-module-demo-0.0.4-1.x86_64.rpm"));
    let base = "/usr/libexec/freesynergy/modules/demo";
    for f in [
        "service",
        "catalog/commands.json",
        "catalog/forms.json",
        "provenance.toml",
    ] {
        assert!(
            list.lines().any(|l| l == format!("{base}/{f}")),
            "{f}: {list}"
        );
    }
    assert!(
        list.contains("/usr/share/licenses/fs-module-demo/LICENSE-MIT"),
        "{list}"
    );
}

#[test]
fn a_hybrid_repo_without_a_binary_packs_the_sheet_alone_noarch() {
    if !have_rpm() {
        return;
    }
    let d = repo("hyb-nobin");
    let out = scratch("hyb-nobin-out");
    let (code, o, e) = cli(&[
        "package",
        "module",
        d.to_str().unwrap(),
        "--name",
        "demo",
        "--pkg-version",
        "0.0.4",
        "--out",
        out.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{o}{e}");
    let list = rpm(&["-qpl"], &out.join("fs-module-demo-0.0.4-1.noarch.rpm"));
    let base = "/usr/libexec/freesynergy/modules/demo";
    assert!(
        !list.lines().any(|l| l == format!("{base}/service")),
        "{list}"
    );
    for f in [
        "catalog/commands.json",
        "catalog/forms.json",
        "provenance.toml",
    ] {
        assert!(
            list.lines().any(|l| l == format!("{base}/{f}")),
            "{f}: {list}"
        );
    }
    assert!(
        list.contains("/usr/share/licenses/fs-module-demo/LICENSE-MIT"),
        "{list}"
    );
}

#[test]
fn a_hybrid_repo_without_a_binary_has_a_windows_msi_source_without_service() {
    let d = repo("hyb-msi");
    let out = scratch("hyb-msi-out");
    let (code, o, e) = cli(&[
        "package",
        "msi",
        "module",
        d.to_str().unwrap(),
        "--name",
        "demo",
        "--pkg-version",
        "0.0.4",
        "--out",
        out.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{o}{e}");
    let wxs = std::fs::read_to_string(out.join("main.wxs")).unwrap();
    assert!(!wxs.contains("service.exe"), "no service binary: {wxs}");
    assert!(out.join("stage").exists(), "the stage folder is written");
}
