//! Pattern: Specification (what `package set` promises: each kind lands where its readers look, a set without its main file is refused).
use fs_blueprint::package_set::{set_spec, SetInput, KINDS};
use std::path::{Path, PathBuf};

#[test]
fn every_kind_lands_below_its_root_and_a_set_without_its_main_file_is_refused() {
    let base = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("set-{}", std::process::id()));
    let folder = base.join("fs-demo");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(base.join("LICENSE"), "text").unwrap();
    let files = [PathBuf::from("LICENSE")];
    let input = SetInput {
        root: &base,
        folder: Path::new("fs-demo"),
        version: "0.1.0",
        release: "1",
        license: "MIT",
        license_files: &files,
        requires: &[],
    };
    for kind in KINDS.iter().filter(|k| k.accepts("fs-demo")) {
        assert!(set_spec(*kind, &input).is_err(), "{}", kind.word());
        let main = folder.join(kind.main_file("fs-demo"));
        std::fs::write(&main, "x").unwrap();
        let spec = set_spec(*kind, &input).unwrap();
        assert_eq!(spec.name, format!("fs-{}-demo", kind.word()));
        let wanted = format!("{}/fs-demo/{}", kind.root(), kind.main_file("fs-demo"));
        assert!(spec.files.iter().any(|f| f.dest == wanted), "{wanted}");
        std::fs::remove_file(main).unwrap();
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_link_or_a_name_that_is_not_text_is_refused() {
    use std::os::unix::{ffi::OsStrExt, fs::symlink};
    let base =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("set-no-{}", std::process::id()));
    let folder = base.join("fs-demo");
    std::fs::create_dir_all(folder.join("sub")).unwrap();
    std::fs::write(folder.join("index.theme"), "x").unwrap();
    std::fs::write(folder.join("sub/a"), "x").unwrap();
    let license = base.join("LICENSE");
    std::fs::write(&license, "text").unwrap();
    let files = [PathBuf::from("LICENSE")];
    let spec = |folder: &str| {
        let input = SetInput {
            root: &base,
            folder: Path::new(folder),
            version: "0.1.0",
            release: "1",
            license: "MIT",
            license_files: &files,
            requires: &[],
        };
        set_spec(KINDS[1], &input).map(|s| s.files)
    };
    let inner = format!("{}/fs-demo/sub/a", KINDS[1].root());
    assert!(spec("fs-demo").unwrap().iter().any(|f| f.dest == inner));
    let refused = |folder: &str, why: &str| {
        let said = spec(folder).err().expect("refused");
        assert!(said.contains(why), "{said}");
    };
    for target in [license.as_path(), base.as_path()] {
        let link = folder.join("sub/link");
        symlink(target, &link).unwrap();
        refused("fs-demo", "a link is not packaged");
        std::fs::remove_file(link).unwrap();
    }
    std::fs::create_dir_all(base.join("linked")).unwrap();
    let root = base.join("linked/fs-demo");
    symlink(&folder, &root).unwrap();
    refused("linked/fs-demo", "a link is not packaged");
    let odd = folder.join(std::ffi::OsStr::from_bytes(b"\xff"));
    std::fs::write(odd, "x").unwrap();
    refused("fs-demo", "the name is not text");
}

/// A checkout `repo` with a good set, and beside it `outside` with a set and a licence of the build machine.
fn checkout(case: &str) -> PathBuf {
    let base =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("set-{case}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    for side in ["repo", "outside"] {
        std::fs::create_dir_all(base.join(side).join("fs-demo")).unwrap();
        std::fs::write(base.join(side).join("fs-demo/index.theme"), "x").unwrap();
        std::fs::write(base.join(side).join("LICENSE"), side).unwrap();
    }
    base
}

fn said(base: &Path, folder: &Path, license: &Path) -> Option<String> {
    let files = [license.to_path_buf()];
    let input = SetInput {
        root: &base.join("repo"),
        folder,
        version: "0.1.0",
        release: "1",
        license: "MIT",
        license_files: &files,
        requires: &[],
    };
    set_spec(KINDS[1], &input).err()
}

/// Both the folder and the licence file of a line are refused for the reason `why`.
fn both_refused(base: &Path, folder: &Path, license: &Path, why: &str) {
    let (good_folder, good_license) = (Path::new("fs-demo"), Path::new("LICENSE"));
    assert_eq!(said(base, good_folder, good_license), None);
    for (f, l) in [(folder, good_license), (good_folder, license)] {
        let said =
            said(base, f, l).unwrap_or_else(|| panic!("packaged {} {}", f.display(), l.display()));
        assert!(said.contains(why), "{said}");
    }
}

#[test]
fn an_absolute_path_is_refused_even_when_it_points_into_the_checkout() {
    let base = checkout("abs");
    for side in ["outside", "repo"] {
        let side = base.join(side);
        both_refused(
            &base,
            &side.join("fs-demo"),
            &side.join("LICENSE"),
            "relative path",
        );
    }
}

#[test]
fn a_path_with_two_dots_is_refused() {
    let base = checkout("dots");
    both_refused(
        &base,
        Path::new("../outside/fs-demo"),
        Path::new("../outside/LICENSE"),
        "relative path",
    );
}

#[cfg(target_os = "linux")]
#[test]
fn a_link_in_a_middle_component_is_refused() {
    let base = checkout("mid");
    std::os::unix::fs::symlink(base.join("outside"), base.join("repo/mid")).unwrap();
    both_refused(
        &base,
        Path::new("mid/fs-demo"),
        Path::new("mid/LICENSE"),
        "a link is not packaged",
    );
}

#[cfg(target_os = "linux")]
#[test]
fn a_linked_file_inside_the_folder_is_refused() {
    let base = checkout("inner");
    let link = base.join("repo/fs-demo/secret");
    std::os::unix::fs::symlink(base.join("outside/LICENSE"), link).unwrap();
    let said = said(&base, Path::new("fs-demo"), Path::new("LICENSE")).expect("refused");
    assert!(said.contains("a link is not packaged"), "{said}");
}

#[cfg(target_os = "linux")]
#[test]
fn a_linked_licence_file_is_refused() {
    let base = checkout("lic");
    std::os::unix::fs::symlink(base.join("outside/LICENSE"), base.join("repo/COPYING")).unwrap();
    let said = said(&base, Path::new("fs-demo"), Path::new("COPYING")).expect("refused");
    assert!(said.contains("a link is not packaged"), "{said}");
}

#[test]
fn the_workflows_kind_installs_flat_below_its_own_folder_and_refuses_any_other_name() {
    let base =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("set-wf-{}", std::process::id()));
    for name in ["workflows", "programs"] {
        std::fs::create_dir_all(base.join(name)).unwrap();
        std::fs::write(base.join(name).join("workflow-aliases.tsv"), "x").unwrap();
    }
    std::fs::write(base.join("LICENSE"), "text").unwrap();
    let files = [PathBuf::from("LICENSE")];
    let kind = KINDS.iter().find(|k| k.word() == "workflows").unwrap();
    let make = |folder: &str| {
        set_spec(
            *kind,
            &SetInput {
                root: &base,
                folder: Path::new(folder),
                version: "0.0.1",
                release: "1",
                license: "MIT",
                license_files: &files,
                requires: &[],
            },
        )
    };
    let spec = make("workflows").unwrap();
    assert_eq!(spec.name, "fs-workflow-flows");
    let wanted = "/usr/share/freesynergy/workflows/workflow-aliases.tsv";
    assert!(spec.files.iter().any(|f| f.dest == wanted), "{wanted}");
    let said = make("programs").err().expect("refused");
    assert!(said.contains("must be named exactly"), "{said}");
}
