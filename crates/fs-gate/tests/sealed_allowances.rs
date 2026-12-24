//! Pattern: Arrange-Act-Assert (the named allowances of the `Caller` in the SHIPPED list: bound to their crate and their file; the repo is a workspace like the real ones).

mod support;

use fs_gate::checks::SealedConstructor;
use support::*;

/// What the shipped list finds in a workspace repo with the member `member` and this one file.
fn found(member: &str, path: &str, text: &str) -> usize {
    found_as(member, member, path, text)
}

/// The same, with the member folder `dir` holding a crate that is named `package`.
fn found_as(dir_name: &str, package: &str, path: &str, text: &str) -> usize {
    let list = include_str!("../../../data/sealed-constructors.toml");
    let manifest = format!("[package]\nname = \"{package}\"\n");
    let dir = checkout(&[
        ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n"),
        (&format!("crates/{dir_name}/Cargo.toml"), &manifest),
        (&format!("crates/{dir_name}/src/lib.rs"), "//! x\n"),
        (path, text),
    ]);
    let repo = read(&dir, 1);
    let check = SealedConstructor::parse(list).unwrap();
    match fs_gate::check::Check::inspect(&check, &repo, &fs_gate::profile::Allowed::default()) {
        fs_gate::check::Inspection::Looked(f) => f.0.len(),
        fs_gate::check::Inspection::CouldNot(why) => panic!("{}", why.0),
    }
}

const MADE_UP: &str = "pub fn t() { let _ = Caller::made_up(1); }\n";
const NEW: &str = "pub fn n() { let _ = Caller::new(1, None); }\n";

#[test]
fn a_test_double_file_of_fs_rpc_is_allowed_in_its_crate_only() {
    let file = "crates/fs-rpc/src/guarded/stamp_tests.rs";
    assert_eq!(found("fs-rpc", file, MADE_UP), 0);
    // the same path under another crate name: red; another file of fs-rpc: red
    assert_eq!(
        found("fs-module-x", file, MADE_UP),
        0,
        "the path is not under that crate, so it is not read"
    );
    assert_eq!(
        found("fs-rpc", "crates/fs-rpc/src/guarded/other.rs", MADE_UP),
        1
    );
}

#[test]
fn the_own_identity_of_the_settings_service_is_not_allowed_by_file_only_its_one_stock_place_is_old()
{
    // a production file is never allowed as a whole: any Caller::new there is a finding of the check (the one old place is in the stock, which the Audit rows of sealed_audit.rs hold)
    let file = "crates/fs-settings-rpc/src/service/config.rs";
    assert_eq!(found("fs-settings-rpc", file, NEW), 1);
}
