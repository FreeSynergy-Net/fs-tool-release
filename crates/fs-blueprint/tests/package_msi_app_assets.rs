//! Pattern: Golden master – the MSI of an app carries the same shipped files as its RPM (`[package.metadata.generate-rpm] assets`): every `/usr/share/freesynergy/..` asset lies below the anchor at the path the starter reads (`--check-shipped`, starter 0.15.1 was red because the MSI held only the binary).
mod common;
use common::{cli, scratch};

const TOML: &str = r#"
[package]
name = "fs-starter-host"
[package.metadata.generate-rpm]
name = "fs-starter"
assets = [
  { source = "target/release/fs-starter", dest = "/usr/bin/fs-starter", mode = "755" },
  { source = "packaging/x.desktop", dest = "/usr/share/applications/x.desktop", mode = "644" },
  { source = "packaging/forms/settings/S-F1-liste.toml", dest = "/usr/share/freesynergy/starter/forms/settings/S-F1-liste.toml", mode = "644" },
  { source = "packaging/themes/styles/*/theme.toml", dest = "/usr/share/freesynergy/themes/styles/", mode = "644" },
  { source = "packaging/dates/*/names.blob", dest = "/usr/share/freesynergy/dates/", mode = "644" },
  { source = "packaging/LICENSE-X", dest = "/usr/share/licenses/fs-starter/LICENSE-X", mode = "644" },
]
"#;

fn repo(name: &str) -> std::path::PathBuf {
    let d = scratch(name);
    for f in [
        "packaging/x.desktop",
        "packaging/forms/settings/S-F1-liste.toml",
        "packaging/themes/styles/dark/theme.toml",
        "packaging/LICENSE-X",
    ] {
        let p = d.join(f);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, "x").unwrap();
    }
    std::fs::write(d.join("Cargo.toml"), TOML).unwrap();
    d
}

/// The folder chain (names) above each `File` of the source, as the installed path below `ProgramFiles64Folder`.
fn installed(wxs: &str) -> Vec<String> {
    let doc = roxmltree::Document::parse(wxs).unwrap();
    let mut out = Vec::new();
    for f in doc.descendants().filter(|n| n.tag_name().name() == "File") {
        let mut parts = vec![f.attribute("Name").unwrap().to_string()];
        let mut up = f.parent();
        while let Some(n) = up {
            if n.tag_name().name() == "Directory" {
                if n.attribute("Id") == Some("ProgramFiles64Folder") {
                    break;
                }
                parts.push(n.attribute("Name").unwrap().to_string());
            }
            up = n.parent();
        }
        parts.reverse();
        out.push(parts.join("/"));
    }
    out
}

#[test]
fn every_shared_asset_of_the_rpm_is_in_the_msi_below_the_anchor() {
    let d = repo("msi_app_assets");
    let out = d.join("wix");
    let (code, _, e) = cli(&[
        "package",
        "msi",
        "app",
        "--name",
        "fs-starter-host",
        "--bin",
        "fs-starter",
        "--assets",
        d.join("Cargo.toml").to_str().unwrap(),
        "--assets-root",
        d.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{e}");
    let files = installed(&std::fs::read_to_string(out.join("main.wxs")).unwrap());
    for want in [
        "FreeSynergy/fs-starter.exe",
        "FreeSynergy/starter/forms/settings/S-F1-liste.toml",
        "FreeSynergy/themes/styles/dark/theme.toml",
        "FreeSynergy/licenses/fs-starter/LICENSE-X",
    ] {
        assert!(
            files.iter().any(|f| f == want),
            "{want} missing in {files:?}"
        );
    }
    assert!(!files.iter().any(|f| f.contains("desktop")), "{files:?}");
}

#[test]
fn a_missing_asset_file_or_an_unknown_destination_is_refused() {
    let d = repo("msi_app_assets_bad");
    std::fs::remove_file(d.join("packaging/forms/settings/S-F1-liste.toml")).unwrap();
    let args = |d: &std::path::Path| {
        cli(&[
            "package",
            "msi",
            "app",
            "--name",
            "n",
            "--bin",
            "n",
            "--assets",
            d.join("Cargo.toml").to_str().unwrap(),
            "--assets-root",
            d.to_str().unwrap(),
            "--out",
            d.join("wix").to_str().unwrap(),
        ])
        .0
    };
    assert_ne!(args(&d), 0);
    let d2 = repo("msi_app_assets_dest");
    let t = TOML.replace("/usr/share/licenses/fs-starter/", "/opt/");
    std::fs::write(d2.join("Cargo.toml"), t).unwrap();
    assert_ne!(args(&d2), 0);
}

#[test]
fn a_source_or_destination_that_leaves_its_folder_is_refused() {
    let run = |name: &str, toml: String| {
        let d = repo(name);
        std::fs::write(d.join("Cargo.toml"), toml).unwrap();
        cli(&[
            "package",
            "msi",
            "app",
            "--name",
            "n",
            "--bin",
            "n",
            "--assets",
            d.join("Cargo.toml").to_str().unwrap(),
            "--assets-root",
            d.to_str().unwrap(),
            "--out",
            d.join("wix").to_str().unwrap(),
        ])
        .0
    };
    let up_dest = TOML.replace(
        "/usr/share/freesynergy/starter/forms",
        "/usr/share/freesynergy/../../x/forms",
    );
    assert_ne!(run("msi_app_assets_up_dest", up_dest), 0);
    let up_src = TOML.replace("packaging/LICENSE-X", "../LICENSE-X");
    assert_ne!(run("msi_app_assets_up_src", up_src), 0);
    let abs_src = TOML.replace("packaging/LICENSE-X", "/etc/passwd");
    assert_ne!(run("msi_app_assets_abs_src", abs_src), 0);
}
