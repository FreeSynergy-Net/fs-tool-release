//! Pattern: Specification (what `package set` promises: each kind lands where its readers look, a set without its main file is refused).
use fs_blueprint::package_set::{set_spec, SetInput, KINDS};
use std::path::Path;

#[test]
fn every_kind_lands_below_its_root_and_a_set_without_its_main_file_is_refused() {
    let base = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("set-{}", std::process::id()));
    let folder = base.join("fs-demo");
    std::fs::create_dir_all(&folder).unwrap();
    let license = base.join("LICENSE");
    std::fs::write(&license, "text").unwrap();
    let files = [license];
    let input = SetInput {
        folder: &folder,
        version: "0.1.0",
        release: "1",
        license: "MIT",
        license_files: &files,
        requires: &[],
    };
    for kind in KINDS {
        assert!(set_spec(kind, &input).is_err(), "{}", kind.word());
        let main = folder.join(kind.main_file("fs-demo"));
        std::fs::write(&main, "x").unwrap();
        let spec = set_spec(kind, &input).unwrap();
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
    let files = [license.clone()];
    let spec = |folder: &Path| {
        let input = SetInput {
            folder,
            version: "0.1.0",
            release: "1",
            license: "MIT",
            license_files: &files,
            requires: &[],
        };
        set_spec(KINDS[1], &input).map(|s| s.files)
    };
    let inner = format!("{}/fs-demo/sub/a", KINDS[1].root());
    assert!(spec(&folder).unwrap().iter().any(|f| f.dest == inner));
    let refused = |folder: &Path, why: &str| {
        let said = spec(folder).err().expect("refused");
        assert!(said.contains(why), "{said}");
    };
    for target in [license.as_path(), base.as_path()] {
        let link = folder.join("sub/link");
        symlink(target, &link).unwrap();
        refused(&folder, "a link is not packaged");
        std::fs::remove_file(link).unwrap();
    }
    std::fs::create_dir_all(base.join("linked")).unwrap();
    let root = base.join("linked/fs-demo");
    symlink(&folder, &root).unwrap();
    refused(&root, "a link is not packaged");
    let odd = folder.join(std::ffi::OsStr::from_bytes(b"\xff"));
    std::fs::write(odd, "x").unwrap();
    refused(&folder, "the name is not text");
}
