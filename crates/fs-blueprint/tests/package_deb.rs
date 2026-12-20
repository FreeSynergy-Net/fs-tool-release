//! Pattern: none (test). `package rpm BAUPLAN --deb` writes the SAME package as the RPM into a `.deb` (ar of `debian-binary`, `control.tar.gz`, `data.tar.gz`): read back here with the
//! readers of the crates (no `dpkg` needed), and the relations of the spec (`Requires`, `Obsoletes`, `Provides`, `Conflicts`, config files, links) in the control file.
mod common;
use common::{cli, data, scratch};
use fs_blueprint::package_deb::DebFormat;
use fs_blueprint::rpm_spec::{Link, Obsolete, Req, ReqKind, RpmSpec, SpecFile};
use std::collections::BTreeMap;
use std::io::Read;

/// The members of a `.deb`: name -> bytes, in file order.
fn members(deb: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut ar = ar::Archive::new(deb);
    let mut v = Vec::new();
    while let Some(e) = ar.next_entry() {
        let mut e = e.unwrap();
        let name = String::from_utf8(e.header().identifier().to_vec()).unwrap();
        let mut b = Vec::new();
        e.read_to_end(&mut b).unwrap();
        v.push((name, b));
    }
    v
}

/// The entries of a `.tar.gz`: path (without a leading `./`) -> (kind, mode, bytes or link target).
fn unpack(gz: &[u8]) -> BTreeMap<String, (tar::EntryType, u32, Vec<u8>)> {
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(gz));
    let mut found = BTreeMap::new();
    for entry in archive.entries().unwrap() {
        let mut entry = entry.unwrap();
        let path = entry
            .path()
            .unwrap()
            .to_string_lossy()
            .trim_start_matches("./")
            .to_string();
        let kind = entry.header().entry_type();
        let mode = entry.header().mode().unwrap();
        let mut body = Vec::new();
        if kind.is_symlink() {
            body = entry
                .link_name()
                .unwrap()
                .unwrap()
                .to_string_lossy()
                .as_bytes()
                .to_vec();
        } else {
            entry.read_to_end(&mut body).unwrap();
        }
        found.insert(path, (kind, mode, body));
    }
    found
}

fn spec() -> RpmSpec {
    RpmSpec {
        name: "fs-thing".into(),
        arch: "noarch".into(),
        version: "1.2.3~rc.1".into(),
        release: "1".into(),
        license: "MIT".into(),
        summary: "A thing".into(),
        description: "First line.\n\nSecond line.".into(),
        url: Some("https://example.org/thing".into()),
        files: vec![
            SpecFile {
                dest: "/usr/share/thing".into(),
                bytes: None,
                mode: 0o750,
                config: false,
            },
            SpecFile {
                dest: "/usr/share/thing/a.txt".into(),
                bytes: Some(b"hello\n".to_vec()),
                mode: 0o644,
                config: false,
            },
            SpecFile {
                dest: "/etc/thing.conf".into(),
                bytes: Some(b"x=1\n".to_vec()),
                mode: 0o644,
                config: true,
            },
        ],
        links: vec![Link {
            dest: "/usr/bin/thing".into(),
            target: "fs-starter".into(),
        }],
        requires: vec![
            Req {
                name: "fs-starter".into(),
                at_least: Some("0.0.14".into()),
                kind: ReqKind::Requires,
            },
            Req {
                name: "fs-extra".into(),
                at_least: None,
                kind: ReqKind::Recommends,
            },
        ],
        provides: vec![
            ("fs-form".into(), "2".into()),
            ("fs-frontend(probe)".into(), "1.2.3".into()),
        ],
        obsoletes: vec![Obsolete {
            name: "fs-old".into(),
            below: "1.0".into(),
            kind: None,
        }],
        conflicts: vec!["fs-other".into()],
        source_date: Some(1_700_000_000),
    }
}

#[test]
fn the_spec_becomes_an_ar_of_three_members_in_the_order_dpkg_needs() {
    let deb = DebFormat::bytes(&spec()).unwrap();
    assert!(deb.starts_with(b"!<arch>\n"));
    let m = members(&deb);
    let names: Vec<&str> = m.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["debian-binary", "control.tar.gz", "data.tar.gz"]);
    assert_eq!(m[0].1, b"2.0\n");
}

#[test]
fn the_control_file_carries_every_relation_of_the_spec() {
    let m = members(&DebFormat::bytes(&spec()).unwrap());
    let ctl = unpack(&m[1].1);
    let text = String::from_utf8(ctl["control"].2.clone()).unwrap();
    for line in [
        "Package: fs-thing",
        "Version: 1.2.3~rc.1-1",
        "Architecture: all",
        "Depends: fs-starter (>= 0.0.14)",
        "Recommends: fs-extra",
        "Provides: fs-form (= 2), fs-frontend-probe (= 1.2.3)",
        "Replaces: fs-old (<< 1.0)",
        "Breaks: fs-old (<< 1.0)",
        "Conflicts: fs-other",
        "Homepage: https://example.org/thing",
        "Description: A thing",
        " First line.",
        " .",
        " Second line.",
    ] {
        assert!(
            text.lines().any(|l| l == line),
            "missing {line:?} in\n{text}"
        );
    }
    assert_eq!(
        String::from_utf8(ctl["conffiles"].2.clone()).unwrap(),
        "/etc/thing.conf\n"
    );
    assert!(text.contains("Installed-Size: 1\n"), "{text}");
}

#[test]
fn the_data_has_files_folders_links_and_matching_md5sums() {
    let m = members(&DebFormat::bytes(&spec()).unwrap());
    let d = unpack(&m[2].1);
    assert_eq!(d["usr/share/thing/a.txt"].2, b"hello\n");
    assert_eq!(
        d["usr/share/thing/"].1, 0o750,
        "an own folder keeps its mode"
    );
    assert_eq!(d["usr/"].1, 0o755, "a folder above is made with 0755");
    let l = &d["usr/bin/thing"];
    assert!(l.0.is_symlink());
    assert_eq!(l.2, b"fs-starter");
    let sums = String::from_utf8(unpack(&m[1].1)["md5sums"].2.clone()).unwrap();
    assert!(
        sums.contains("b1946ac92492d2347c6235b4d2611184  usr/share/thing/a.txt\n"),
        "{sums}"
    );
    assert!(sums.contains("etc/thing.conf"), "{sums}");
}

#[test]
fn the_same_spec_and_source_date_give_the_same_bytes() {
    assert_eq!(
        DebFormat::bytes(&spec()).unwrap(),
        DebFormat::bytes(&spec()).unwrap()
    );
}

#[test]
fn the_cpu_names_and_the_file_name_follow_debian() {
    let mut s = spec();
    for (rpm, deb) in [("noarch", "all"), ("x86_64", "amd64"), ("aarch64", "arm64")] {
        s.arch = rpm.into();
        assert_eq!(
            DebFormat::file_name(&s).unwrap(),
            format!("fs-thing_1.2.3~rc.1-1_{deb}.deb")
        );
    }
    s.arch = "riscv64".into();
    assert!(DebFormat::file_name(&s).is_err());
}

#[test]
fn a_value_that_would_break_the_control_file_is_refused() {
    let mut s = spec();
    s.name = "fs-thing\nEvil: yes".into();
    assert!(DebFormat::bytes(&s).is_err());
    let mut s = spec();
    s.version = "1 2".into();
    assert!(DebFormat::bytes(&s).is_err());
    let mut s = spec();
    s.files[1].dest = "/usr/../etc/x".into();
    assert!(DebFormat::bytes(&s).is_err());
    let mut s = spec();
    s.files[1].dest = "usr/share/relative".into();
    assert!(DebFormat::bytes(&s).is_err());
}

#[test]
fn package_rpm_with_deb_writes_the_deb_of_the_program_and_no_rpm() {
    let out = scratch("deb-demo");
    let bp = data("ok").join("scaffold.toml");
    let (code, o, e) = cli(&[
        "package",
        "rpm",
        bp.to_str().unwrap(),
        "--deb",
        "--source-date",
        "1700000000",
        "--out",
        out.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{o}{e}");
    let file = out.join("fs-demo_0.0.1-1_all.deb");
    let m = members(&std::fs::read(&file).unwrap());
    let text = String::from_utf8(unpack(&m[1].1)["control"].2.clone()).unwrap();
    assert!(
        text.contains("Package: fs-demo\n") && text.contains("Depends: "),
        "{text}"
    );
    assert!(text.contains("fs-starter (>= 0.0.14)"), "{text}");
    let d = unpack(&m[2].1);
    assert!(
        d.keys()
            .any(|k| k.starts_with("usr/share/freesynergy/programs/demo/")),
        "{d:?}"
    );
    assert!(d["usr/bin/fs-demo"].0.is_symlink());
    assert!(
        !out.join("fs-demo-0.0.1-1.noarch.rpm").exists(),
        "no RPM beside it"
    );
    assert!(o.contains("fs-demo_0.0.1-1_all.deb"), "{o}");
}

#[test]
fn deb_and_msi_exclude_each_other() {
    let bp = data("ok").join("scaffold.toml");
    let (code, _o, e) = cli(&[
        "package",
        "msi",
        "data",
        bp.to_str().unwrap(),
        "--deb",
        "--out",
        "x",
    ]);
    assert_ne!(code, 0);
    assert!(e.contains("--deb"), "{e}");
}
