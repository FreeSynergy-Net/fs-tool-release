#![cfg(target_os = "linux")]
//! Pattern: none (test). `fs-blueprint package module` and the optional `workflows/` of a module folder: its flow files go flat into
//! `/usr/share/freesynergy/workflows` (the folder the workflow service reads by default); no `workflows/` changes nothing; a folder or a link inside is refused.
mod common;
use common::{cli, have_rpm, rpm, scratch};
use std::path::{Path, PathBuf};

fn module(name: &str, flows: &[(&str, &str)]) -> (PathBuf, PathBuf) {
    let d = scratch(name);
    std::fs::create_dir_all(d.join("catalog")).unwrap();
    for (f, t) in [
        ("catalog/commands.json", "[]"),
        ("catalog/forms.json", "{}"),
        ("catalog/settings.toml", "version = \"0.1\"\nsetting = []\n"),
        ("metainfo.xml", "<component/>"),
        ("LICENSE-MIT", "MIT"),
        ("LICENSE-APACHE", "Apache"),
        ("service", "\u{7f}ELF"),
    ] {
        std::fs::write(d.join(f), t).unwrap();
    }
    if !flows.is_empty() {
        std::fs::create_dir_all(d.join("workflows")).unwrap();
        for (f, t) in flows {
            std::fs::write(d.join("workflows").join(f), t).unwrap();
        }
    }
    let bin = d.join("service");
    (d, bin)
}

fn make(out: &Path, d: &Path, bin: &Path) -> (i32, String) {
    let (code, o, e) = cli(&[
        "package",
        "module",
        d.to_str().unwrap(),
        "--name",
        "workflow",
        "--pkg-version",
        "0.0.4",
        "--binary",
        bin.to_str().unwrap(),
        "--arch",
        "x86_64",
        "--out",
        out.to_str().unwrap(),
    ]);
    (code, format!("{o}{e}"))
}

fn list_of(flows: &[(&str, &str)], tag: &str) -> String {
    let (d, bin) = module(tag, flows);
    let out = scratch(&format!("{tag}-out"));
    let (code, msg) = make(&out, &d, &bin);
    assert_eq!(code, 0, "{msg}");
    rpm(
        &["-qpl"],
        &out.join("fs-module-workflow-0.0.4-1.x86_64.rpm"),
    )
}

#[test]
fn flow_files_go_flat_into_the_modules_own_subfolder() {
    if !have_rpm() {
        return;
    }
    let list = list_of(
        &[("a.one.direct.yaml", "x"), ("b.two.shown.yaml", "y")],
        "wf-ok",
    );
    for f in ["a.one.direct.yaml", "b.two.shown.yaml"] {
        assert!(
            list.lines()
                .any(|l| l == format!("/usr/share/freesynergy/workflows/workflow/{f}")),
            "{f}: {list}"
        );
    }
    assert!(
        list.lines()
            .any(|l| l == "/usr/share/freesynergy/workflows"),
        "the package owns its folder: {list}"
    );
}

#[test]
fn a_module_without_workflows_is_unchanged() {
    if !have_rpm() {
        return;
    }
    let list = list_of(&[], "wf-none");
    assert!(!list.contains("freesynergy/workflows"), "{list}");
}

#[test]
fn a_folder_or_a_link_inside_workflows_is_refused() {
    let (d, bin) = module("wf-bad", &[("a.yaml", "x")]);
    std::fs::create_dir_all(d.join("workflows/sub")).unwrap();
    let out = scratch("wf-bad-out");
    let (code, msg) = make(&out, &d, &bin);
    assert_ne!(code, 0, "{msg}");
    assert!(msg.contains("only plain files"), "{msg}");
    std::fs::remove_dir_all(d.join("workflows/sub")).unwrap();
    std::os::unix::fs::symlink("/etc/hostname", d.join("workflows/link.yaml")).unwrap();
    let (code, msg) = make(&out, &d, &bin);
    assert_ne!(code, 0, "{msg}");
}
