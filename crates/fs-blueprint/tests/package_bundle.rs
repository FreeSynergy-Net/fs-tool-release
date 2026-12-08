#![cfg(target_os = "linux")]
//! `fs-blueprint package bundle`: the program package plus the linked binary, read back with the system `rpm -qp`.
mod common;
use common::{cli, data, have_rpm, make_demo, rpm, scratch};
use std::path::{Path, PathBuf};
use std::process::Command;

fn make_bundle(out: &Path) -> PathBuf {
    std::fs::create_dir_all(out).unwrap();
    let binary = out.join("built");
    std::fs::write(&binary, "dummy").unwrap();
    let bp = data("ok").join("scaffold.toml");
    let (code, o, e) = cli(&[
        "package",
        "bundle",
        bp.to_str().unwrap(),
        "--binary",
        binary.to_str().unwrap(),
        "--arch",
        "x86_64",
        "--out",
        out.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{o}{e}");
    out.join("fs-demo-bundle-0.0.1-1.x86_64.rpm")
}

#[test]
fn the_bundle_has_the_files_of_the_program_package_and_the_binary() {
    if !have_rpm() {
        return;
    }
    let program = rpm(&["-qpl"], &make_demo(&scratch("bnd-prog"), &[]));
    let bundle = make_bundle(&scratch("bnd-files"));
    // the same paths: the command is a link there and the binary here
    let want: Vec<&str> = program.lines().collect();
    assert!(want.contains(&"/usr/bin/fs-demo"), "{program}");
    assert_eq!(rpm(&["-qpl"], &bundle).lines().collect::<Vec<_>>(), want);
    let modes = rpm(&["-qplv"], &bundle);
    assert!(
        modes
            .lines()
            .any(|l| l.starts_with("-rwxr-xr-x") && l.ends_with("/usr/bin/fs-demo")),
        "{modes}"
    );
}

#[test]
fn the_bundle_requires_only_the_filesystem_and_conflicts_with_the_program_package() {
    if !have_rpm() {
        return;
    }
    let f = make_bundle(&scratch("bnd-req"));
    let req = rpm(&["-qpR"], &f);
    let real: Vec<&str> = req.lines().filter(|l| !l.starts_with("rpmlib(")).collect();
    assert_eq!(real, ["freesynergy-filesystem"]);
    assert_eq!(rpm(&["-qp", "--conflicts"], &f).trim(), "fs-demo");
    assert_eq!(rpm(&["-qp", "--recommends"], &f).trim(), "");
}

#[test]
fn the_desktop_entry_starts_the_binary() {
    if !have_rpm() {
        return;
    }
    let f = make_bundle(&scratch("bnd-desk"));
    let out = Command::new("sh")
        .arg("-c")
        .arg(format!(
            "rpm2cpio '{}' | cpio -i --to-stdout '*.desktop' 2>/dev/null",
            f.display()
        ))
        .output()
        .unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("Exec=fs-demo\n"), "{text}");
    assert!(!text.contains("fs-starter"), "{text}");
}

#[test]
fn no_binary_or_a_starter_floor_makes_no_package() {
    let out = scratch("bnd-bad");
    let bp = data("ok").join("scaffold.toml");
    let base = [
        "package",
        "bundle",
        bp.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
    ];
    assert_eq!(cli(&base).0, 2);
    let missing = [&base[..], &["--binary", "/nonexistent"]].concat();
    assert_eq!(cli(&missing).0, 2);
    let floor = [&missing[..], &["--starter-min", "0.0.9"]].concat();
    assert_eq!(cli(&floor).0, 2);
    assert!(!out.exists());
}
