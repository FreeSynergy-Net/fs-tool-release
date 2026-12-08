#![cfg(target_os = "linux")]
//! Pattern: none (test). `replaces` of `[program]` becomes `Obsoletes: <id> < <below>` of the made RPM (read back with the system `rpm -qp`), never a
//! `Provides` of the old name; the `.desktop` entry starts the program with `--program` (the bare word would be taken for a PATH by the host).
mod common;
use common::{cli, data, have_rpm, rpm, scratch};
use std::path::{Path, PathBuf};
use std::process::Command;

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let t = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy(&e.path(), &t);
        } else {
            std::fs::copy(e.path(), t).unwrap();
        }
    }
}

/// The demo folder with `extra` written after the `[program]` line.
fn folder(name: &str, extra: &str) -> PathBuf {
    let dir = scratch(name);
    copy(&data("ok"), &dir);
    let file = dir.join("scaffold.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    let text = text.replacen("[program]\n", &format!("[program]\n{extra}\n"), 1);
    std::fs::write(&file, text).unwrap();
    dir
}

fn make(dir: &Path) -> (i32, String, PathBuf) {
    let out = dir.join("out");
    let bp = dir.join("scaffold.toml");
    let (code, o, e) = cli(&[
        "package",
        "rpm",
        bp.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
    ]);
    (
        code,
        format!("{o}{e}"),
        out.join("fs-demo-0.0.1-1.noarch.rpm"),
    )
}

#[test]
fn replaces_becomes_obsoletes_and_never_a_provides() {
    if !have_rpm() {
        return;
    }
    let dir = folder(
        "repl",
        "replaces = [{ id = \"fs-packages\", below = \"0.0.23\" }]",
    );
    let (code, text, f) = make(&dir);
    assert_eq!(code, 0, "{text}");
    let ob = rpm(&["-qp", "--obsoletes"], &f);
    assert_eq!(
        ob.lines().collect::<Vec<_>>(),
        ["fs-packages < 0.0.23"],
        "{ob}"
    );
    let pr = rpm(&["-qp", "--provides"], &f);
    assert!(!pr.contains("fs-packages"), "{pr}");
}

#[test]
fn without_replaces_there_is_no_obsoletes() {
    if !have_rpm() {
        return;
    }
    let dir = folder("repl-none", "");
    let (code, text, f) = make(&dir);
    assert_eq!(code, 0, "{text}");
    assert_eq!(rpm(&["-qp", "--obsoletes"], &f).trim(), "");
}

#[test]
fn the_desktop_entry_of_that_package_says_program() {
    if !have_rpm() {
        return;
    }
    let dir = folder(
        "repl-desk",
        "replaces = [{ id = \"fs-packages\", below = \"0.0.23\" }]",
    );
    let (code, text, f) = make(&dir);
    assert_eq!(code, 0, "{text}");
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
}

#[test]
fn a_bad_replaces_stops_the_package_with_a_code() {
    for (name, extra, code) in [
        (
            "r-empty",
            "replaces = [{ id = \"\", below = \"0.0.23\" }]",
            "field-empty{table=program.replaces, field=id}",
        ),
        (
            "r-ver",
            "replaces = [{ id = \"fs-packages\", below = \"0.23\" }]",
            "semver-invalid{key=program.replaces.below, found=0.23}",
        ),
        (
            "r-self",
            "replaces = [{ id = \"fs-demo\", below = \"0.0.1\" }]",
            "replaces-self{name=fs-demo}",
        ),
        (
            "r-space",
            "replaces = [{ id = \"fs packages\", below = \"0.0.23\" }]",
            "replaces-id-invalid{found=fs packages}",
        ),
        (
            "r-upper",
            "replaces = [{ id = \"Fs-packages\", below = \"0.0.23\" }]",
            "replaces-id-invalid{found=Fs-packages}",
        ),
        (
            "r-twice",
            "replaces = [{ id = \"fs-packages\", below = \"0.0.23\" }, { id = \"fs-packages\", below = \"0.0.20\" }]",
            "replaces-duplicate{name=fs-packages}",
        ),
    ] {
        let dir = folder(name, extra);
        let (rc, text, f) = make(&dir);
        assert_ne!(rc, 0, "{name}: {text}");
        assert!(text.contains(code), "{name}: {text}");
        assert!(!f.exists(), "{name}");
    }
}

#[test]
fn the_manifest_reads_replaces_and_refuses_unknown_keys_in_it() {
    let text = std::fs::read_to_string(data("ok").join("scaffold.toml")).unwrap();
    let with = |x: &str| text.replacen("[program]\n", &format!("[program]\n{x}\n"), 1);
    let bp = fs_blueprint::model::Blueprint::from_toml(&with(
        "replaces = [{ id = \"fs-packages\", below = \"0.0.23\" }]",
    ))
    .unwrap();
    assert_eq!(bp.program.replaces.len(), 1);
    assert_eq!(bp.program.replaces[0].id, "fs-packages");
    assert_eq!(bp.program.replaces[0].below, "0.0.23");
    assert!(fs_blueprint::model::Blueprint::from_toml(&with(
        "replaces = [{ id = \"fs-packages\", below = \"0.0.23\", provides = true }]"
    ))
    .is_err());
}
