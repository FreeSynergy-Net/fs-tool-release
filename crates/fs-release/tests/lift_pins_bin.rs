//! Pattern: none (test). Default path of the lift step `pins`: it hands the fs-ci beside it over as `FS_CI_BIN` unless one is named.

use fs_release::lift::bin_env;
use std::path::Path;

const EXE: &str = "/own/fs-ci";

fn kv(k: &str, v: &str) -> (String, String) {
    (k.to_string(), v.to_string())
}

#[test]
fn nothing_named_sets_the_own_binary() {
    let got = bin_env(&[kv("OTHER", "x")], false, Some(Path::new(EXE)));
    assert_eq!(got, vec![kv("FS_CI_BIN", EXE)]);
}

#[test]
fn named_in_opts_or_process_env_stays_untouched() {
    assert_eq!(
        bin_env(&[kv("FS_CI_BIN", "/x")], false, Some(Path::new(EXE))).len(),
        0
    );
    assert_eq!(bin_env(&[], true, Some(Path::new(EXE))).len(), 0);
}

#[test]
fn unknown_own_path_sets_nothing() {
    assert_eq!(bin_env(&[], false, None).len(), 0);
}
