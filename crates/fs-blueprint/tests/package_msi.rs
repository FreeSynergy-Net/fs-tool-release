//! Pattern: Golden master (the `WiX` source and the stage folder of `package msi app|module|data` are read back as XML and as files; the `UpgradeCode` is pinned) – runs on every system, no `WiX` needed.
mod common;
use common::{cli, data, scratch};
use fs_blueprint::package_msi::{upgrade_code, Art};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

fn module_folder(name: &str) -> (PathBuf, PathBuf) {
    let d = scratch(name);
    std::fs::create_dir_all(d.join("catalog")).unwrap();
    for (f, t) in [
        ("catalog/commands.json", "[]"),
        ("catalog/forms.json", "{}"),
        ("catalog/settings.toml", "version = \"0.1\"\nsetting = []\n"),
        ("metainfo.xml", "<component/>"),
        ("LICENSE-MIT", "MIT"),
        ("LICENSE-APACHE", "Apache"),
        ("service.exe", "MZ"),
    ] {
        std::fs::write(d.join(f), t).unwrap();
    }
    (d.clone(), d.join("service.exe"))
}

fn wxs(out: &Path) -> String {
    std::fs::read_to_string(out.join("main.wxs")).unwrap()
}

/// Every id is unique, every Component is referenced exactly once, and the file sources are the ones asked for.
fn check_wxs(text: &str) -> Vec<String> {
    let doc = roxmltree::Document::parse(text).expect("the WiX source is well formed XML");
    let mut ids = HashSet::new();
    let (mut comps, mut refs, mut sources) = (HashSet::new(), HashSet::new(), Vec::new());
    for n in doc.descendants().filter(roxmltree::Node::is_element) {
        if let Some(id) = n.attribute("Id") {
            if n.tag_name().name() != "ComponentRef" {
                assert!(ids.insert(id.to_string()), "duplicate id {id}");
            }
        }
        match n.tag_name().name() {
            "Component" => {
                comps.insert(n.attribute("Id").unwrap().to_string());
            }
            "ComponentRef" => {
                assert!(refs.insert(n.attribute("Id").unwrap().to_string()));
            }
            "File" => sources.push(n.attribute("Source").unwrap().to_string()),
            "Permission" | "PermissionEx" => panic!("no explicit rights: files inherit"),
            _ => {}
        }
    }
    assert_eq!(comps, refs, "every component is in the feature once");
    sources
}

#[test]
fn the_upgrade_code_is_fixed_per_kind_and_name() {
    assert_eq!(
        upgrade_code(Art::Module, "fs-module-planning"),
        upgrade_code(Art::Module, "fs-module-planning")
    );
    assert_ne!(
        upgrade_code(Art::Module, "fs-module-planning"),
        upgrade_code(Art::Module, "fs-module-person")
    );
    assert_ne!(upgrade_code(Art::App, "x"), upgrade_code(Art::Data, "x"));
    // pinned: a change of this value breaks the update of every installed package (a new product instead of an upgrade)
    assert_eq!(
        upgrade_code(Art::Module, "fs-module-planning"),
        "551A1E0F-8ABD-5BF2-95F9-3A6BD3132633"
    );
}

#[test]
fn a_module_goes_to_modules_name_service_exe() {
    let (d, bin) = module_folder("msi-module");
    let out = scratch("msi-module-out");
    let (code, _, e) = cli(&[
        "package",
        "msi",
        "module",
        d.to_str().unwrap(),
        "--name",
        "planning",
        "--pkg-version",
        "0.0.4",
        "--binary",
        bin.to_str().unwrap(),
        "--arch",
        "x86_64",
        "--out",
        out.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{e}");
    let text = wxs(&out);
    let sources = check_wxs(&text);
    assert!(
        sources.contains(&"$(var.Stage)\\service.exe".to_string()),
        "{sources:?}"
    );
    assert!(sources.contains(&"$(var.Stage)\\catalog\\commands.json".to_string()));
    assert!(text.contains(&format!(
        "UpgradeCode=\"{}\"",
        upgrade_code(Art::Module, "fs-module-planning")
    )));
    assert!(
        text.contains("Name=\"FreeSynergy\"")
            && text.contains("Name=\"modules\"")
            && text.contains("Name=\"planning\"")
    );
    assert!(
        text.contains("Id=\"ProgramFiles64Folder\"")
            && text.contains("Platform=\"x64\"")
            && text.contains("perMachine")
    );
    assert!(!text.contains("fs-starter\\bin") && !text.contains("Name=\"bin\""));
    for f in [
        "service.exe",
        "catalog/forms.json",
        "catalog/settings.toml",
        "catalog/forms.json",
        "metainfo.xml",
        "LICENSE-MIT",
        "LICENSE-APACHE",
    ] {
        assert!(out.join("stage").join(f).is_file(), "{f} is staged");
    }
    // the version is no part of the source: the same UpgradeCode and the same text for the next version
    let again = scratch("msi-module-out2");
    let (code, ..) = cli(&[
        "package",
        "msi",
        "module",
        d.to_str().unwrap(),
        "--name",
        "planning",
        "--pkg-version",
        "0.0.5",
        "--binary",
        bin.to_str().unwrap(),
        "--arch",
        "x86_64",
        "--out",
        again.to_str().unwrap(),
    ]);
    assert_eq!(code, 0);
    assert_eq!(text, wxs(&again));
}

#[test]
fn a_data_package_goes_to_programs_name_and_has_no_desktop_file() {
    let out = scratch("msi-data-out");
    let bp = data("ok").join("scaffold.toml");
    let (code, _, e) = cli(&[
        "package",
        "msi",
        "data",
        bp.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{e}");
    let text = wxs(&out);
    let sources = check_wxs(&text);
    assert!(
        sources.contains(&"$(var.Stage)\\scaffold.toml".to_string()),
        "{sources:?}"
    );
    assert!(text.contains("Name=\"programs\"") && text.contains("Name=\"demo\""));
    assert!(sources.iter().all(|s| !s.ends_with(".desktop")));
    assert!(out.join("stage/scaffold.toml").is_file());
    assert!(text.contains(&format!(
        "UpgradeCode=\"{}\"",
        upgrade_code(Art::Data, "fs-demo")
    )));
}

#[test]
fn an_app_goes_to_the_anchor_not_to_a_bin_folder() {
    let out = scratch("msi-app-out");
    let (code, _, e) = cli(&[
        "package",
        "msi",
        "app",
        "--name",
        "fs-starter",
        "--bin",
        "fs-starter",
        "--out",
        out.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{e}");
    let text = wxs(&out);
    let sources = check_wxs(&text);
    assert_eq!(
        sources,
        vec!["$(var.CargoTargetBinDir)\\fs-starter.exe".to_string()]
    );
    assert!(
        text.contains("Name=\"FreeSynergy\"")
            && !text.contains("Name=\"bin\"")
            && !text.contains("<Directory Id=\"r2\"")
    );
    assert!(!out.join("stage").exists());
}

#[test]
fn wrong_words_are_refused() {
    let out = scratch("msi-bad");
    let o = out.to_str().unwrap();
    assert_eq!(cli(&["package", "msi", "--out", o]).0, 2);
    assert_eq!(cli(&["package", "msi", "tar", "--out", o]).0, 2);
    assert_eq!(
        cli(&["package", "msi", "app", "--out", o]).0,
        2,
        "an app needs --name and --bin"
    );
    assert_eq!(
        cli(&["package", "msi", "app", "--name", "x", "--bin", "x"]).0,
        2,
        "no --out"
    );
    assert!(!out.exists(), "nothing is written on an error");
}

#[test]
fn the_flow_files_of_a_module_go_to_its_own_workflows_folder() {
    let (d, bin) = module_folder("msi-module-flows");
    std::fs::create_dir_all(d.join("workflows")).unwrap();
    std::fs::write(d.join("workflows/encounter.fight.show.yaml"), "name: x\n").unwrap();
    let out = scratch("msi-module-flows-out");
    let (code, _, e) = cli(&[
        "package",
        "msi",
        "module",
        d.to_str().unwrap(),
        "--name",
        "workflow",
        "--pkg-version",
        "0.4.1",
        "--binary",
        bin.to_str().unwrap(),
        "--arch",
        "x86_64",
        "--out",
        out.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{e}");
    let sources = check_wxs(&wxs(&out));
    assert!(
        sources.contains(&"$(var.Stage)\\workflows\\encounter.fight.show.yaml".to_string()),
        "{sources:?}"
    );
    assert!(out
        .join("stage/workflows/encounter.fight.show.yaml")
        .is_file());
}
