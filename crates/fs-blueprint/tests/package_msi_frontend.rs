//! Pattern: Golden master (the `WiX` source and the stage folder of `package msi frontend` are read back as XML and as files; runs on every system, no `WiX` needed). The layout is the one the starter reads on Windows: `<ProgramFiles>\FreeSynergy\frontends\<program>\<id>.metainfo.xml` and the layout file (`forms\...`) below it, the same relative files as the RPM of the frontend.
mod common;
use common::{cli, data, scratch};
use fs_blueprint::package_frontend::FRONTENDS_DIR;
use fs_blueprint::package_msi::{upgrade_code, Art, ANCHOR_DIR};
use std::path::Path;

fn make(name: &str, extra: &str) -> (std::path::PathBuf, String) {
    let out = scratch(name);
    let mut bp = data("ok").join("scaffold.toml");
    if !extra.is_empty() {
        let dir = scratch(&format!("{name}-src"));
        std::fs::create_dir_all(dir.join("forms")).unwrap();
        std::fs::create_dir_all(dir.join("catalog")).unwrap();
        for f in [
            "LICENSE-MIT",
            "LICENSE-APACHE",
            "forms/demo.toml",
            "catalog/settings.toml",
        ] {
            std::fs::copy(data("ok").join(f), dir.join(f)).unwrap();
        }
        std::fs::copy(
            data("ok").join("forms/demo.toml"),
            dir.join("forms/list.toml"),
        )
        .unwrap();
        let text = std::fs::read_to_string(&bp).unwrap() + extra;
        bp = dir.join("scaffold.toml");
        std::fs::write(&bp, text).unwrap();
    }
    let (code, o, e) = cli(&[
        "package",
        "msi",
        "frontend",
        bp.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{o}{e}");
    (out, o)
}

fn wxs(out: &Path, package: &str) -> String {
    std::fs::read_to_string(out.join(package).join("main.wxs")).unwrap()
}

/// The folder names from the top of the install tree down to the `File` that has this `Name`.
fn chain(text: &str, file: &str) -> Vec<String> {
    let doc = roxmltree::Document::parse(text).expect("well formed WiX");
    let f = doc
        .descendants()
        .find(|n| n.tag_name().name() == "File" && n.attribute("Name") == Some(file))
        .unwrap_or_else(|| panic!("no File {file}"));
    let mut names: Vec<String> = f
        .ancestors()
        .filter(|n| n.tag_name().name() == "Directory")
        .filter_map(|n| n.attribute("Name").map(str::to_string))
        .collect();
    names.reverse();
    names
}

#[test]
fn a_frontend_goes_to_frontends_program_below_the_anchor_like_the_starter_reads_it() {
    let (out, said) = make("msi-frontend", "");
    let pkg = "fs-frontend-demo-board";
    let text = wxs(&out, pkg);
    // `SourceDir` is the root (`ProgramFiles64Folder` has no Name); the rest is the starter's `<anchor>\frontends\<program>`
    assert_eq!(
        chain(&text, "board.metainfo.xml")[1..],
        [ANCHOR_DIR, "frontends", "demo"]
    );
    assert_eq!(
        chain(&text, "demo.toml")[1..],
        [ANCHOR_DIR, "frontends", "demo", "forms"]
    );
    // the layout of the licence is per package: two frontends of one program never share a file
    assert_eq!(
        chain(&text, "LICENSE-MIT")[1..],
        [ANCHOR_DIR, "frontends", "demo", "licenses", pkg]
    );
    assert!(text.contains("Id=\"ProgramFiles64Folder\"") && text.contains("perMachine"));
    assert!(
        !text.contains("<Permission"),
        "files inherit the folder rights"
    );
    assert!(text.contains(&format!(
        "UpgradeCode=\"{}\"",
        upgrade_code(Art::Frontend, pkg)
    )));
    assert!(said.contains(pkg), "{said}");
    for f in [
        "board.metainfo.xml",
        "forms/demo.toml",
        "licenses/fs-frontend-demo-board/LICENSE-MIT",
        "licenses/fs-frontend-demo-board/LICENSE-APACHE",
    ] {
        assert!(
            out.join(pkg).join("stage").join(f).is_file(),
            "{f} is staged"
        );
    }
    // the starter reads `*.metainfo.xml` of the folder: it is the manifest of the frontend
    let manifest = std::fs::read_to_string(out.join(pkg).join("stage/board.metainfo.xml")).unwrap();
    assert!(
        manifest.contains("<value key=\"fs:frontend-id\">board</value>"),
        "{manifest}"
    );
}

#[test]
fn the_folder_words_come_from_the_rpm_folders_and_one_anchor() {
    // the Windows word of a kind is the last word of its RPM folder: the two layouts cannot drift apart
    assert!(FRONTENDS_DIR.ends_with("/frontends"));
    assert_eq!(ANCHOR_DIR, "FreeSynergy");
    let (out, _) = make("msi-frontend-words", "");
    let text = wxs(&out, "fs-frontend-demo-board");
    assert!(text.contains("Name=\"frontends\""));
    // the other kinds keep their words and a frontend never lands in them
    assert!(!text.contains("Name=\"modules\"") && !text.contains("Name=\"programs\""));
}

#[test]
fn the_kind_is_known_by_its_word_and_has_its_own_upgrade_code() {
    assert_eq!(Art::parse("frontend"), Some(Art::Frontend));
    assert_eq!(Art::parse("data"), Some(Art::Data));
    assert_eq!(Art::parse("nonsense"), None);
    assert_ne!(
        upgrade_code(Art::Frontend, "fs-frontend-demo-board"),
        upgrade_code(Art::Data, "fs-frontend-demo-board")
    );
    assert!(!Art::Frontend.inner_from_name() && Art::Module.inner_from_name());
}

#[test]
fn two_frontends_of_one_program_are_two_msis_that_share_no_file() {
    let extra =
        "\n[[frontend]]\nstandard = \"list\"\nlayout = \"forms/list.toml\"\ncovers = \"all\"\n";
    let (out, _) = make("msi-frontend-two", extra);
    let (a, b) = (
        wxs(&out, "fs-frontend-demo-board"),
        wxs(&out, "fs-frontend-demo-list"),
    );
    assert_ne!(
        upgrade_code(Art::Frontend, "fs-frontend-demo-board"),
        upgrade_code(Art::Frontend, "fs-frontend-demo-list")
    );
    assert!(a.contains("board.metainfo.xml") && !a.contains("list.metainfo.xml"));
    assert!(b.contains("list.metainfo.xml") && !b.contains("board.metainfo.xml"));
    // licences sit in a folder of their own package, never beside the other's
    assert_eq!(
        chain(&b, "LICENSE-MIT")[1..],
        [
            ANCHOR_DIR,
            "frontends",
            "demo",
            "licenses",
            "fs-frontend-demo-list"
        ]
    );
}

#[test]
fn msi_needs_an_out_folder() {
    let bp = data("ok").join("scaffold.toml");
    let (code, _, e) = cli(&["package", "msi", "frontend", bp.to_str().unwrap()]);
    assert_eq!(code, 2);
    assert!(e.contains("--out"), "{e}");
}
