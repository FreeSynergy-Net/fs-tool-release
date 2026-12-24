//! Pattern: Arrange-Act-Assert (the check `sealed-constructor`: a sealed value is made only where its owner says; forms from the data list).

mod support;

use fs_gate::checks::SealedConstructor;
use support::*;

const DATA: &str = r#"
[[sealed]]
name = "Caller"
crate = "fs-kernel-os"
allowed = ["src/link/"]
forbidden = ["literal Caller", "call Caller::new"]
tests_ok = true
[[sealed.outside_allow]]
crate = "fs-module-x"
path = "src/fake_shelf.rs"
reason = "a test fake of the shelf"

[[sealed]]
name = "Verified"
crate = "fs-kernel-signing"
allowed = ["src/"]
forbidden = ["call Verified::by", "impl Verifier"]
"#;

fn red(files: &[(&str, &str)], pkg: &str) -> Vec<String> {
    let cargo = format!("[package]\nname = \"{pkg}\"\n");
    let mut all = vec![("Cargo.toml", cargo.as_str()), ("src/lib.rs", "//! x\n")];
    all.extend_from_slice(files);
    let dir = checkout(&all);
    let repo = read(&dir, 1);
    let check = SealedConstructor::parse(DATA).unwrap();
    match fs_gate::check::Check::inspect(&check, &repo, &fs_gate::profile::Allowed::default()) {
        fs_gate::check::Inspection::Looked(f) => {
            f.0.into_iter()
                .map(|f| {
                    format!(
                        "{}:{}",
                        f.spot.file.0.file_name().unwrap().to_string_lossy(),
                        f.spot.line
                    )
                })
                .collect()
        }
        fs_gate::check::Inspection::CouldNot(why) => panic!("{}", why.0),
    }
}

const MAKE: &str = "pub fn a() {\n    let _ = Caller { id: 1 };\n    let _ = Caller::new(1);\n}\n";

#[test]
fn a_literal_and_a_call_outside_the_owner_folder_are_found_and_inside_it_are_not() {
    assert_eq!(red(&[("src/other.rs", MAKE)], "fs-kernel-os").len(), 2);
    assert_eq!(
        red(&[("src/link/caller.rs", MAKE)], "fs-kernel-os").len(),
        0
    );
    // a consumer crate, same text: red in src and green in tests
    assert_eq!(red(&[("src/use.rs", MAKE)], "fs-module-x").len(), 2);
    assert_eq!(red(&[("tests/t.rs", MAKE)], "fs-module-x").len(), 0);
}

#[test]
fn an_outside_file_with_a_reason_is_allowed_and_a_whole_word_miss_is_not_a_hit() {
    assert_eq!(red(&[("src/fake_shelf.rs", MAKE)], "fs-module-x").len(), 0);
    let miss = "pub fn a() { let _ = CallerId { id: 1 }; let _ = Other::new(1); }\n";
    assert_eq!(red(&[("src/y.rs", miss)], "fs-module-x").len(), 0);
}

#[test]
fn every_impl_of_the_trait_counts_blanket_and_generic_ones_too() {
    let files = [
        ("src/a.rs", "impl Verifier for A {}\n"),
        ("src/b.rs", "impl<T: Clone> Verifier for T {}\n"),
        ("src/c.rs", "impl<T> a::Verifier for Box<T> {}\n"),
        ("src/d.rs", "pub fn m() { let _ = Verified::by(1); }\n"),
    ];
    assert_eq!(red(&files, "fs-module-x").len(), 4);
    // the owner crate may; tests are not exempt for this entry
    assert_eq!(red(&files, "fs-kernel-signing").len(), 0);
    let in_tests = [("tests/a.rs", "impl Verifier for A {}\n")];
    assert_eq!(red(&in_tests, "fs-module-x").len(), 1);
}

#[test]
fn a_bad_list_is_refused_and_the_shipped_list_parses() {
    assert!(SealedConstructor::parse("[[sealed]]\nname = \"A\"\ncrate = \"c\"\nallowed = [\"src/\"]\nforbidden = [\"nonsense\"]\n").is_err());
    let no_reason = "[[sealed]]\nname = \"A\"\ncrate = \"c\"\nallowed = [\"src/\"]\nforbidden = [\"literal A\"]\n[[sealed.outside_allow]]\ncrate = \"c\"\npath = \"x.rs\"\nreason = \" \"\n";
    assert!(SealedConstructor::parse(no_reason).is_err());
    let _ = SealedConstructor::embedded();
}
