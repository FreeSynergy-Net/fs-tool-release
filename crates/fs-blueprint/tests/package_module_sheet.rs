#![cfg(target_os = "linux")]
//! Module data mode: a sheet module (root `commands.toml`, no `Cargo.toml`) is packaged without a binary, `catalog/commands.json` is generated at package time and never committed.
mod common;
use common::{cli, have_rpm, rpm, scratch};
use std::path::{Path, PathBuf};

const SHEET: &str = "module = \"demo\"\ncontract = \"demo\"\ncontract_version = \"0.1.0\"\nscope = \"own-contract\"\nform_source_level = 2\nprovides = []\ncommands = []\nhost = \">= 0.3\"\n";

fn sheet_folder(name: &str) -> PathBuf {
    let d = scratch(name);
    std::fs::create_dir_all(d.join("catalog")).unwrap();
    std::fs::create_dir_all(d.join("data")).unwrap();
    std::fs::create_dir_all(d.join("samples")).unwrap();
    for (f, t) in [
        ("commands.toml", SHEET),
        ("catalog/forms.json", "{}"),
        ("catalog/settings.toml", "version = \"0.1\"\nsetting = []\n"),
        ("data/roles.toml", "roles = []\n"),
        ("samples.toml", "samples = []\n"),
        ("samples/a.bin", "x"),
        (
            "metainfo.xml",
            "<component><releases><release version=\"0.0.4\"/></releases></component>",
        ),
        ("LICENSE-MIT", "MIT"),
        ("LICENSE-APACHE", "Apache"),
    ] {
        std::fs::write(d.join(f), t).unwrap();
    }
    d
}

fn make(out: &Path, d: &Path, version: &str) -> (i32, String) {
    let (code, o, e) = cli(&[
        "package",
        "module",
        d.to_str().unwrap(),
        "--name",
        "demo",
        "--pkg-version",
        version,
        "--out",
        out.to_str().unwrap(),
    ]);
    (code, format!("{o}{e}"))
}

#[test]
fn a_sheet_module_is_a_noarch_package_without_service_and_with_generated_commands() {
    if !have_rpm() {
        return;
    }
    let d = sheet_folder("sheet-ok");
    let out = scratch("sheet-ok-out");
    let (code, msg) = make(&out, &d, "0.0.4");
    assert_eq!(code, 0, "{msg}");
    let f = out.join("fs-module-demo-0.0.4-1.noarch.rpm");
    let files = rpm(&["-qpl"], &f);
    assert!(
        files.contains("/modules/demo/catalog/commands.json"),
        "{files}"
    );
    assert!(files.contains("/modules/demo/provenance.toml"), "{files}");
    assert!(files.contains("/modules/demo/data/roles.toml"), "{files}");
    assert!(
        files.contains("/modules/demo/samples.toml")
            && files.contains("/modules/demo/samples/a.bin"),
        "the sample set is packed: {files}"
    );
    assert!(!files.contains("/service"), "no service binary: {files}");
    assert!(
        rpm(&["-qpR"], &f).contains("fs-object-host"),
        "the host line is a requirement"
    );
    assert!(
        !d.join("catalog/commands.json").exists(),
        "nothing is written into the repo"
    );
}

#[test]
fn two_builds_are_byte_equal() {
    if !have_rpm() {
        return;
    }
    let d = sheet_folder("sheet-twice");
    let (a, b) = (scratch("sheet-twice-a"), scratch("sheet-twice-b"));
    assert_eq!(make(&a, &d, "0.0.4").0, 0);
    assert_eq!(make(&b, &d, "0.0.4").0, 0);
    let name = "fs-module-demo-0.0.4-1.noarch.rpm";
    assert_eq!(rpm(&["-qpl"], &a.join(name)), rpm(&["-qpl"], &b.join(name)));
    let (j1, j2) = (
        cli(&["commands", d.to_str().unwrap(), "--check"]),
        cli(&["commands", d.to_str().unwrap(), "--check"]),
    );
    assert_eq!((j1.0, j2.0), (0, 0));
}

#[test]
fn a_committed_commands_json_is_refused() {
    let d = sheet_folder("sheet-copy");
    std::fs::write(d.join("catalog/commands.json"), "{}").unwrap();
    let (code, msg) = make(&scratch("sheet-copy-out"), &d, "0.0.4");
    assert_ne!(code, 0);
    assert!(msg.contains("stop rule 3"), "{msg}");
    assert_ne!(cli(&["commands", d.to_str().unwrap(), "--check"]).0, 0);
}

#[test]
fn tag_and_metainfo_must_say_one_version() {
    let d = sheet_folder("sheet-version");
    let (code, msg) = make(&scratch("sheet-version-out"), &d, "0.0.5");
    assert_ne!(code, 0);
    assert!(msg.contains("one version"), "{msg}");
}

#[test]
fn the_commands_check_alone_reads_the_version_from_the_metainfo_and_write_is_refused() {
    let d = sheet_folder("sheet-check");
    assert_eq!(cli(&["commands", d.to_str().unwrap(), "--check"]).0, 0);
    assert_eq!(
        cli(&["commands", d.to_str().unwrap()]).0,
        1,
        "a sheet module commits no commands.json"
    );
    assert!(!d.join("catalog/commands.json").exists());
}

#[test]
fn a_sheet_module_has_a_windows_msi_source_without_service() {
    let d = sheet_folder("sheet-msi");
    let out = scratch("sheet-msi-out");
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

#[test]
fn the_compare_against_the_previous_tag_is_red_on_a_breaking_patch_and_ok_on_a_minor() {
    let release = |d: &Path, v: &str| {
        std::fs::write(
            d.join("metainfo.xml"),
            format!("<component><releases><release version=\"{v}\"/></releases></component>"),
        )
        .unwrap();
    };
    let prev = sheet_folder("sheet-cmp-prev");
    let kind = "\n[[kinds]]\nkind = \"things\"\nobject = \"Thing\"\nnames = \"name\"\nlabel = \"demo.thing\"\nsets = [{ \"set\" = \"records\", \"version\" = 1 }]\n";
    std::fs::write(prev.join("commands.toml"), format!("{SHEET}{kind}")).unwrap();
    let now = sheet_folder("sheet-cmp-now");
    std::fs::write(now.join("commands.toml"), SHEET.replace("0.1.0", "0.2.0")).unwrap();
    let (p, n) = (prev.to_str().unwrap(), now.to_str().unwrap());
    release(&now, "0.0.5");
    let (code, o, e) = cli(&["commands", n, "--compare", p]);
    assert_eq!(code, 1, "{o}{e}");
    assert!(
        o.contains("kind `things` removed") && o.contains("patch"),
        "{o}"
    );
    release(&now, "0.1.0");
    let (code, o, e) = cli(&["commands", n, "--compare", p]);
    assert_eq!(code, 1, "the CHANGELOG must name it: {o}{e}");
    std::fs::write(
        now.join("CHANGELOG.md"),
        "# Changelog\n\n## 0.1.0\n\n- Removed: the kind things\n",
    )
    .unwrap();
    let (code, o, e) = cli(&["commands", n, "--compare", p]);
    assert_eq!(code, 0, "{o}{e}");
    assert!(o.contains("allowed by the version step"), "{o}");
}

#[test]
fn the_sheet_answer_is_one_and_a_carrier_crate_anywhere_is_refused() {
    let d = sheet_folder("sheet-answer");
    let (code, o, _) = cli(&["commands", "--sheet", d.to_str().unwrap()]);
    assert_eq!(
        (code, o.trim()),
        (0, "{\"sheet\":true,\"version\":\"0.0.4\"}")
    );
    let (code, o, _) = cli(&[
        "commands",
        "--sheet",
        scratch("sheet-answer-none").to_str().unwrap(),
    ]);
    assert_eq!((code, o.trim()), (1, "{\"sheet\":false}"));
    std::fs::write(d.join("metainfo.xml"), "<component/>").unwrap();
    assert_eq!(
        cli(&["commands", "--sheet", d.to_str().unwrap()]).0,
        2,
        "no <release>: refused, never a made-up version"
    );
    std::fs::write(d.join("metainfo.xml"), "<release version=\"0.0.4\"/>").unwrap();
    std::fs::create_dir_all(d.join("crates/old/src")).unwrap();
    std::fs::write(d.join("crates/old/src/lib.rs"), "").unwrap();
    assert_eq!(cli(&["commands", "--sheet", d.to_str().unwrap()]).0, 2);
    let (code, o, e) = cli(&["commands", d.to_str().unwrap(), "--check"]);
    assert_ne!(code, 0);
    assert!(
        format!("{o}{e}").contains("crates/old/src/lib.rs"),
        "{o}{e}"
    );
    assert_ne!(
        make(&scratch("sheet-answer-out"), &d, "0.0.4").0,
        0,
        "no package either"
    );
}

#[test]
fn a_build_folder_that_git_ignores_is_no_carrier_but_an_untracked_rust_file_is() {
    let d = sheet_folder("sheet-git");
    let git = |args: &[&str]| {
        let s = std::process::Command::new("git")
            .arg("-C")
            .arg(&d)
            .args(args)
            .output()
            .unwrap();
        assert!(s.status.success(), "{args:?}");
    };
    git(&["init", "-q"]);
    std::fs::write(d.join(".gitignore"), "target/\n").unwrap();
    std::fs::create_dir_all(d.join("target/debug/build/x/out")).unwrap();
    std::fs::write(d.join("target/debug/build/x/out/private.rs"), "").unwrap();
    assert_eq!(
        cli(&["commands", "--sheet", d.to_str().unwrap()]).0,
        0,
        "the ignored target folder of a CI step is no carrier"
    );
    assert_eq!(cli(&["commands", d.to_str().unwrap(), "--check"]).0, 0);
    std::fs::create_dir_all(d.join("crates/old")).unwrap();
    std::fs::write(d.join("crates/old/lib.rs"), "").unwrap();
    assert_eq!(
        cli(&["commands", "--sheet", d.to_str().unwrap()]).0,
        2,
        "an untracked file that is not ignored counts"
    );
}
