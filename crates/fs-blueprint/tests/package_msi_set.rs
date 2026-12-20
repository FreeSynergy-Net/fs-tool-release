//! Pattern: Golden master (the `WiX` source and the stage folder of `package msi set` are read back as XML and as files; runs on every system, no `WiX` needed). A set is a kind of data package: the files are the ones of the RPM of `package set`, below the anchor `<ProgramFiles>\FreeSynergy\` in the folder of the readers of its kind (the RPM root without `/usr/share/[freesynergy/]`).
//! One test function: the command reads the checkout from the folder it is called in, so the test changes into a scratch checkout once (no other test of this binary runs beside it).
mod common;
use common::{cli, scratch};
use std::path::Path;

/// (kind word, folder, main file, a file in a sub folder, the folders below the anchor the readers search)
type Case<'a> = (&'a str, &'a str, &'a str, &'a str, &'a [&'a str]);
use fs_blueprint::package_msi::{upgrade_code, Art, ANCHOR_DIR};
use fs_blueprint::package_set::KINDS;

/// The folder names from the top of the install tree down to the `File` that has this `Name` (the first is `SourceDir`).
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

/// One kind: the MSI source of a set folder of this kind and what lies where.
fn check_case(base: &Path, (word, folder, main, deep, below): Case) {
    let dir = base.join(folder);
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::write(dir.join(main), "main").unwrap();
    std::fs::write(dir.join("sub").join(deep), "deep").unwrap();
    let out = base.join(format!("out-{word}"));
    let (code, said, err) = cli(&[
        "package",
        "msi",
        "set",
        word,
        folder,
        "--pkg-version",
        "0.1.0",
        "--license",
        "MIT OR Apache-2.0",
        "--license-file",
        "LICENSE-MIT",
        "--license-file",
        "LICENSE-APACHE",
        "--out",
        out.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{word}: {said}{err}");
    let kind = KINDS.iter().find(|k| k.word() == word).unwrap();
    let package = kind.package(folder);
    let text = std::fs::read_to_string(out.join(&package).join("main.wxs")).unwrap();
    let mut want = vec!["SourceDir".to_string(), ANCHOR_DIR.to_string()];
    want.extend(below.iter().map(ToString::to_string));
    assert_eq!(chain(&text, main), want, "{word}");
    want.push("sub".into());
    assert_eq!(chain(&text, deep), want, "{word}");
    // the licence is per package, like the files of a frontend
    assert_eq!(
        chain(&text, "LICENSE-MIT"),
        ["SourceDir", ANCHOR_DIR, "licenses", &package],
        "{word}"
    );
    assert!(text.contains("perMachine") && !text.contains("<Permission"));
    assert!(text.contains(&format!(
        "UpgradeCode=\"{}\"",
        upgrade_code(Art::Set, &package)
    )));
    assert!(said.contains(&package), "{said}");
    // the same files as the RPM, the same bytes
    let stage = out.join(&package).join("stage");
    let rel = below.join("/");
    for f in [
        format!("{rel}/{main}"),
        format!("{rel}/sub/{deep}"),
        format!("licenses/{package}/LICENSE-APACHE"),
    ] {
        assert!(stage.join(&f).is_file(), "{word}: {f} is staged");
    }
    assert_eq!(
        std::fs::read_to_string(stage.join(format!("{rel}/sub/{deep}"))).unwrap(),
        "deep"
    );
}

fn refusals(base: &Path) {
    // a refusal of the RPM is a refusal of the MSI (a folder name that would leave the flow root)
    std::fs::create_dir_all(base.join("other")).unwrap();
    std::fs::write(base.join("other/workflow-aliases.tsv"), "x").unwrap();
    let (code, _, err) = cli(&[
        "package",
        "msi",
        "set",
        "workflows",
        "other",
        "--pkg-version",
        "0.1.0",
        "--license",
        "MIT",
        "--license-file",
        "LICENSE-MIT",
        "--out",
        base.join("o").to_str().unwrap(),
    ]);
    assert_ne!(code, 0);
    assert!(err.contains("must be named exactly"), "{err}");
    // no --out is no MSI source
    let (code, _, err) = cli(&[
        "package",
        "msi",
        "set",
        "workflows",
        "workflows",
        "--pkg-version",
        "0.1.0",
        "--license",
        "MIT",
        "--license-file",
        "LICENSE-MIT",
    ]);
    assert_ne!(code, 0);
    assert!(err.contains("--out"), "{err}");
}

#[test]
fn a_set_goes_where_the_readers_of_its_kind_look_below_the_anchor_with_the_files_of_the_rpm() {
    let base = scratch("msi-set");
    std::fs::create_dir_all(&base).unwrap();
    std::fs::write(base.join("LICENSE-MIT"), "mit").unwrap();
    std::fs::write(base.join("LICENSE-APACHE"), "apache").unwrap();
    let cases: [Case; 4] = [
        (
            "workflows",
            "workflows",
            "workflow-aliases.tsv",
            "flow-a.yaml",
            &["workflows"],
        ),
        (
            "icons",
            "fs-demo",
            "index.theme",
            "a.svg",
            &["themes", "icons", "fs-demo"],
        ),
        (
            "theme",
            "fs-demo",
            "fs-demo.css",
            "a.css",
            &["themes", "styles", "fs-demo"],
        ),
        (
            "sounds",
            "fs-demo",
            "index.theme",
            "a.oga",
            &["sounds", "fs-demo"],
        ),
    ];
    std::env::set_current_dir(&base).unwrap();
    for case in cases {
        check_case(&base, case);
    }
    refusals(&base);
}
