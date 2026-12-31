#![cfg(target_os = "linux")]
//! `fs-blueprint package rpm|release`: the made RPM is read back with the system `rpm -qp` (files, requires, arch, desktop entry, no signature).
mod common;
use common::{cli, data, have_rpm, make_demo, rpm, scratch, FP};
use std::path::{Path, PathBuf};
use std::process::Command;

#[test]
fn the_program_package_has_exactly_the_files_of_the_decision() {
    if !have_rpm() {
        return;
    }
    let f = make_demo(&scratch("files"), &["--starter-min", "0.0.13"]);
    let list = rpm(&["-qpl"], &f);
    let want = [
        "/usr/bin/fs-demo",
        "/usr/share/applications/net.freesynergy.Demo.desktop",
        "/usr/share/freesynergy/programs/demo",
        "/usr/share/freesynergy/programs/demo/catalog",
        "/usr/share/freesynergy/programs/demo/catalog/settings.toml",
        "/usr/share/freesynergy/programs/demo/forms",
        "/usr/share/freesynergy/programs/demo/forms/demo.toml",
        "/usr/share/freesynergy/programs/demo/scaffold.toml",
        "/usr/share/licenses/fs-demo",
        "/usr/share/licenses/fs-demo/LICENSE-APACHE",
        "/usr/share/licenses/fs-demo/LICENSE-MIT",
    ];
    assert_eq!(list.lines().collect::<Vec<_>>(), want);
    let info = rpm(
        &["-qp", "--qf", "%{NAME} %{VERSION} %{ARCH} %{LICENSE}\n"],
        &f,
    );
    assert_eq!(info.trim(), "fs-demo 0.0.1 noarch MIT OR Apache-2.0");
}

#[test]
fn requires_come_from_the_blueprint_and_the_option() {
    if !have_rpm() {
        return;
    }
    // lower than the floor: ignored, the floor stays
    let f = make_demo(&scratch("req"), &["--starter-min", "0.0.13"]);
    let req = rpm(&["-qpR"], &f);
    assert!(req.lines().any(|l| l == "fs-starter >= 0.0.14"), "{req}");
    assert!(!req.contains("fs-starter >= 0.0.13"), "{req}");
    // `board` is a component (display only): no package of its own, so no Requires
    assert!(!req.contains("fs-module-board"), "{req}");
    assert!(req.lines().any(|l| l == "freesynergy-filesystem"), "{req}");
    // without the option the floor is v0.0.14, the first fs-starter that can be started as the command of a program
    let plain = make_demo(&scratch("req2"), &[]);
    let req = rpm(&["-qpR"], &plain);
    assert!(req.lines().any(|l| l == "fs-starter >= 0.0.14"), "{req}");
    // the option can only raise the floor
    let higher = make_demo(&scratch("req3"), &["--starter-min", "0.0.19"]);
    let req = rpm(&["-qpR"], &higher);
    assert!(req.lines().any(|l| l == "fs-starter >= 0.0.19"), "{req}");
    assert!(!req.contains("fs-starter >= 0.0.14"), "{req}");
}

#[test]
fn the_desktop_entry_starts_the_command_of_the_program() {
    if !have_rpm() {
        return;
    }
    let f = make_demo(&scratch("desk"), &[]);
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
    assert!(text.contains("Categories=Office;\n"), "{text}");
}

#[test]
fn nothing_is_signed_locally() {
    if !have_rpm() {
        return;
    }
    let f = make_demo(&scratch("sig"), &[]);
    assert!(rpm(&["-qp", "--qf", "%{SIGPGP:pgpsig}|%{RSAHEADER:pgpsig}"], &f).contains("(none)"));
}

#[test]
fn a_blueprint_with_findings_makes_no_package() {
    let out = scratch("bad");
    let bp = data("ok").join("scaffold.toml");
    let text = std::fs::read_to_string(&bp)
        .unwrap()
        .replace("capability = \"demo\"", "capability = \"nonsense\"");
    let dir = scratch("bad-src");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("scaffold.toml"), text).unwrap();
    let (code, ..) = cli(&[
        "package",
        "rpm",
        dir.join("scaffold.toml").to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
    ]);
    assert_ne!(code, 0);
    assert!(!out.exists());
}

fn key() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../release-signing-key.asc")
}

#[test]
fn the_release_package_has_repo_file_and_key_with_one_channel() {
    if !have_rpm() {
        return;
    }
    let out = scratch("rel");
    let (code, o, e) = cli(&[
        "package",
        "release",
        "--key",
        key().to_str().unwrap(),
        "--fingerprint",
        FP,
        "--pages-url",
        "https://pages.invalid/Repository",
        "--out",
        out.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{o}{e}");
    let f = out.join(format!(
        "freesynergy-release-{}-1.noarch.rpm",
        env!("CARGO_PKG_VERSION")
    ));
    let list = rpm(&["-qpl"], &f);
    assert_eq!(
        list.lines().collect::<Vec<_>>(),
        [
            "/etc/pki/rpm-gpg/RPM-GPG-KEY-freesynergy",
            "/etc/yum.repos.d/freesynergy.repo"
        ]
    );
    let cfg = rpm(&["-qpc"], &f);
    assert!(cfg.contains("freesynergy.repo"));
    let repo = fs_blueprint::package_rpm::repo_file("https://pages.invalid/Repository");
    assert!(
        repo.contains("enabled=1")
            && repo.contains("gpgcheck=1")
            && repo.contains("repo_gpgcheck=1")
    );
}

#[test]
fn the_release_package_is_refused_without_a_pages_address_or_with_a_secret_key() {
    let out = scratch("relbad");
    let k = key();
    let (code, ..) = cli(&[
        "package",
        "release",
        "--key",
        k.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
    ]);
    assert_eq!(code, 2);
    let secret = scratch("secret");
    std::fs::create_dir_all(&secret).unwrap();
    let sk = secret.join("k.asc");
    std::fs::write(&sk, "-----BEGIN PGP PRIVATE KEY BLOCK-----\nx\n").unwrap();
    let (code, ..) = cli(&[
        "package",
        "release",
        "--key",
        sk.to_str().unwrap(),
        "--fingerprint",
        FP,
        "--pages-url",
        "https://x.invalid",
        "--out",
        out.to_str().unwrap(),
    ]);
    assert_eq!(code, 2);
    assert!(!out.exists());
}

#[test]
fn changelog_and_build_host_tags_exist_and_the_package_is_reproducible_with_a_source_date() {
    if !have_rpm() {
        return;
    }
    let (a, b) = (scratch("rep-a"), scratch("rep-b"));
    let fa = make_demo(&a, &["--source-date", "1700000000"]);
    let fb = make_demo(&b, &["--source-date", "1700000000"]);
    assert_eq!(std::fs::read(&fa).unwrap(), std::fs::read(&fb).unwrap());
    let tags = rpm(&["-qp", "--qf", "%{BUILDHOST}|%{CHANGELOGNAME}"], &fa);
    assert_eq!(tags, "fs-blueprint|FreeSynergy");
    let desc = rpm(&["-qp", "--qf", "%{DESCRIPTION}"], &fa);
    assert!(desc.lines().all(|l| l.len() <= 79), "{desc}");
}

/// Copies a folder of plain files (the fixture of the program) to a new place.
fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_tree(&path, &target);
        } else {
            std::fs::copy(&path, &target).unwrap();
        }
    }
}

#[test]
fn the_install_layout_travels_in_the_package_at_the_same_relative_path_as_in_the_repo() {
    if !have_rpm() {
        return;
    }
    let repo = scratch("layout-repo");
    copy_tree(&data("ok"), &repo);
    let layout = "[layout]\nformat = 3\nname = \"fs-demo-layout\"\nprogram = \"demo\"\nversion = \"0.0.1\"\nhost = \"fs-engine-blinc-window\"\n";
    std::fs::create_dir_all(repo.join("packaging/layout")).unwrap();
    std::fs::write(repo.join("packaging/layout/fs-demo-layout.toml"), layout).unwrap();
    let out = scratch("layout-out");
    let (code, o, e) = cli(&[
        "package",
        "rpm",
        repo.join("scaffold.toml").to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{o}{e}");
    let list = rpm(&["-qpl"], &out.join("fs-demo-0.0.1-1.noarch.rpm"));
    for want in [
        "/usr/share/freesynergy/programs/demo/packaging",
        "/usr/share/freesynergy/programs/demo/packaging/layout",
        "/usr/share/freesynergy/programs/demo/packaging/layout/fs-demo-layout.toml",
    ] {
        assert!(list.lines().any(|l| l == want), "{want} missing in\n{list}");
    }
}

#[test]
fn a_link_at_packaging_or_at_layout_is_refused_and_no_package_is_made() {
    if !have_rpm() {
        return;
    }
    let real = scratch("layout-link-real");
    std::fs::create_dir_all(real.join("layout")).unwrap();
    std::fs::write(
        real.join("layout/fs-demo-layout.toml"),
        "[layout]\nformat = 3\n",
    )
    .unwrap();
    // the folder `packaging` itself is a link
    let repo = scratch("layout-link-repo");
    copy_tree(&data("ok"), &repo);
    std::os::unix::fs::symlink(&real, repo.join("packaging")).unwrap();
    let out = scratch("layout-link-out");
    let (code, text, err) = cli(&[
        "package",
        "rpm",
        repo.join("scaffold.toml").to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
    ]);
    assert_ne!(code, 0, "{text}{err}");
    assert!(
        format!("{text}{err}").contains("a link is not packaged"),
        "{text}{err}"
    );
    assert!(!out.join("fs-demo-0.0.1-1.noarch.rpm").exists());
    // the folder `layout` is a link (packaging itself is a plain folder)
    let repo2 = scratch("layout-link-repo2");
    copy_tree(&data("ok"), &repo2);
    std::fs::create_dir_all(repo2.join("packaging")).unwrap();
    std::os::unix::fs::symlink(real.join("layout"), repo2.join("packaging/layout")).unwrap();
    let out2 = scratch("layout-link-out2");
    let (code, text, err) = cli(&[
        "package",
        "rpm",
        repo2.join("scaffold.toml").to_str().unwrap(),
        "--out",
        out2.to_str().unwrap(),
    ]);
    assert_ne!(code, 0, "{text}{err}");
    assert!(
        format!("{text}{err}").contains("a link is not packaged"),
        "{text}{err}"
    );
    assert!(!out2.join("fs-demo-0.0.1-1.noarch.rpm").exists());
}
