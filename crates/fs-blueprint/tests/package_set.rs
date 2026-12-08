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
