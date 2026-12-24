//! Pattern: Arrange-Act-Assert (the Verifier minting gate, rows of the check `sealed-constructor`: who may make a proof; consuming stays green, minting goes red).

mod support;

use fs_gate::checks::SealedConstructor;
use support::*;

/// The shape of the shipped entries for the proofs (the real list is read by `the_shipped_list_guards_the_three_proofs`).
const DATA: &str = r#"
[[sealed]]
name = "Verified"
crate = "fs-kernel-signing"
owner_prefixes = ["fs-signing-"]
allowed = ["src/", "tests/"]
forbidden = ["call Verified::by", "impl Verifier"]
never = ["derive Deserialize", "derive Default", "impl-for Deserialize", "impl-for Default", "impl-for From", "impl-for TryFrom"]
[[sealed.outside_allow]]
crate = "fs-package"
path = "tests/common/mod.rs"
reason = "a test verifier"
[[sealed.outside_allow]]
crate = "fs-package"
path = "src/check.rs"
in_cfg_test = true
reason = "inline test module"

[[sealed]]
name = "Directory"
crate = "fs-kernel-formats"
allowed = ["src/"]
forbidden = ["call Directory::made"]
never = ["arg from_directory=Purpose::catalog"]
"#;

fn red_in(data: &str, files: &[(&str, &str)], pkg: &str) -> Vec<String> {
    let cargo = format!("[package]\nname = \"{pkg}\"\n");
    let mut all = vec![("Cargo.toml", cargo.as_str()), ("src/lib.rs", "//! x\n")];
    all.extend_from_slice(files);
    let dir = checkout(&all);
    let repo = read(&dir, 1);
    let check = SealedConstructor::parse(data).unwrap();
    match fs_gate::check::Check::inspect(&check, &repo, &fs_gate::profile::Allowed::default()) {
        fs_gate::check::Inspection::Looked(f) => f.0.into_iter().map(|f| f.seen.0).collect(),
        fs_gate::check::Inspection::CouldNot(why) => panic!("{}", why.0),
    }
}

fn red(files: &[(&str, &str)], pkg: &str) -> Vec<String> {
    red_in(DATA, files, pkg)
}

#[test]
fn consuming_a_proof_stays_green_and_minting_one_goes_red() {
    // receive, hold, read: no entry needed
    let consume = "pub fn read(proof: Verified) -> usize { proof.len() }\npub struct Holder { p: Verified }\n";
    assert_eq!(
        red(&[("src/use.rs", consume)], "fs-module-x"),
        Vec::<String>::new()
    );
    // mint: the call of `by` and an impl of the verifier trait
    let mint = "pub fn m(v: &dyn Verifier) { let _ = Verified::by(v, 1, 2); }\nimpl Verifier for Mine {}\n";
    assert_eq!(red(&[("src/mint.rs", mint)], "fs-module-x").len(), 2);
}

#[test]
fn the_defining_crate_and_the_signer_family_may_mint_others_in_src_may_not() {
    let mint = "pub fn m(v: &dyn Verifier) { let _ = Verified::by(v, 1, 2); }\n";
    assert_eq!(
        red(&[("src/a.rs", mint)], "fs-kernel-signing"),
        Vec::<String>::new()
    );
    assert_eq!(
        red(&[("src/detached.rs", mint)], "fs-signing-openpgp"),
        Vec::<String>::new()
    );
    // a name that only looks like the family
    assert_eq!(red(&[("src/a.rs", mint)], "fs-signing").len(), 1);
    assert_eq!(red(&[("src/a.rs", mint)], "fs-module-signing-x").len(), 1);
    // tests of a consumer are NOT exempt for this entry; a listed test file is
    assert_eq!(red(&[("tests/t.rs", mint)], "fs-module-x").len(), 1);
    let listed = red(&[("tests/common/mod.rs", mint)], "fs-package");
    assert_eq!(listed, Vec::<String>::new());
    // the entry is bound to its crate: the same path in another crate is red
    assert_eq!(
        red(&[("tests/common/mod.rs", mint)], "fs-module-x").len(),
        1
    );
}

#[test]
fn a_proof_made_from_bytes_a_default_or_a_conversion_is_red_even_in_the_owner_crate() {
    let derive = "#[derive(Debug, Clone, serde::Deserialize)]\npub struct Verified { d: u8 }\n";
    let default = "impl Default for Verified { fn default() -> Self { Self { d: 0 } } }\n";
    let from = "impl From<u8> for Verified { fn from(d: u8) -> Self { Self { d } } }\nimpl TryFrom<u8> for Verified { type Error = (); fn try_from(_: u8) -> Result<Self, ()> { Err(()) } }\n";
    assert_eq!(red(&[("src/v.rs", derive)], "fs-kernel-signing").len(), 1);
    assert_eq!(red(&[("src/v.rs", default)], "fs-kernel-signing").len(), 1);
    assert_eq!(red(&[("src/v.rs", from)], "fs-kernel-signing").len(), 2);
    // Clone and Debug are fine; another type of the same crate may derive what it likes
    let fine = "#[derive(Debug, Clone, PartialEq, Eq)]\npub struct Verified { d: u8 }\n#[derive(Default, serde::Deserialize)]\npub struct Other;\nimpl From<u8> for Other { fn from(_: u8) -> Self { Other } }\n";
    assert_eq!(
        red(&[("src/v.rs", fine)], "fs-kernel-signing"),
        Vec::<String>::new()
    );
    // the same text in a test of the owner is red as well
    assert_eq!(red(&[("tests/v.rs", derive)], "fs-kernel-signing").len(), 1);
}

#[test]
fn every_caller_of_from_directory_passes_the_fixed_purpose_constant() {
    let good = "pub fn a() { let _ = Merge::from_directory(dir(), Purpose::catalog()); let _ = m.from_directory(dir(), Purpose::catalog()); }\n";
    assert_eq!(
        red(&[("src/g.rs", good)], "fs-module-x"),
        Vec::<String>::new()
    );
    // a purpose built from data, a plain variable, a missing argument, the method form: all red
    let bad = "pub fn a(p: Purpose) {\n let _ = Merge::from_directory(dir(), Purpose::new(read()));\n let _ = Merge::from_directory(dir(), p);\n let _ = m.from_directory(dir(), p);\n let _ = from_directory(dir());\n}\n";
    assert_eq!(red(&[("src/b.rs", bad)], "fs-module-x").len(), 4);
    // tests are not exempt: a test must not teach a second way either
    assert_eq!(red(&[("tests/b.rs", bad)], "fs-module-x").len(), 4);
}

#[test]
fn a_bad_never_form_is_refused() {
    let bad = |never: &str| {
        format!("[[sealed]]\nname = \"A\"\ncrate = \"c\"\nallowed = [\"src/\"]\nforbidden = [\"literal A\"]\nnever = [\"{never}\"]\n")
    };
    assert!(SealedConstructor::parse(&bad("derive ")).is_err());
    assert!(SealedConstructor::parse(&bad("arg from_directory")).is_err());
    assert!(SealedConstructor::parse(&bad("arg =Purpose::catalog")).is_err());
    assert!(SealedConstructor::parse(&bad("nonsense")).is_err());
    assert!(SealedConstructor::parse(&bad("derive Deserialize")).is_ok());
}

#[test]
fn the_shipped_list_guards_the_three_proofs() {
    let text = include_str!("../../../data/sealed-constructors.toml");
    for name in ["Verified", "MessageVerified", "Vouched"] {
        assert!(
            text.contains(&format!("name = \"{name}\"")),
            "{name} has no entry"
        );
    }
    // the shipped list (read as text) rejects minting in a fresh consumer crate in all three ways
    let mint = "pub fn m(v: &dyn Verifier, w: &dyn MessageVerifier, t: &dyn SourceTrust) { let _ = Verified::by(v); let _ = MessageVerified::by(w); let _ = Vouched::by(t); }\nimpl MessageVerifier for X {}\n";
    let found = red_in(text, &[("src/m.rs", mint)], "fs-module-x");
    assert_eq!(found.len(), 4, "{found:?}");
    // Vouched is made by the catalogs crate and by the trust objects of the signing family, nowhere else
    assert_eq!(
        red_in(
            text,
            &[(
                "src/m.rs",
                "pub fn m(t: &dyn SourceTrust) { let _ = Vouched::by(t); }\n"
            )],
            "fs-signing-openpgp"
        )
        .len(),
        0
    );
    // an outside file always has a reason (the parser refuses an empty one), and the check.rs entry names its inline test module
    assert!(
        text.contains("crates/fs-package/src/check.rs") && text.contains("#[cfg(test)] module")
    );
}

#[test]
fn an_outside_entry_for_a_cfg_test_scope_allows_only_the_hits_inside_it() {
    let inside = "#[cfg(test)]\nmod tests {\n    impl Verifier for Nothing {}\n}\n";
    let outside = "impl Verifier for Real {}\n";
    let file = "src/check.rs";
    assert_eq!(red(&[(file, inside)], "fs-package"), Vec::<String>::new());
    // a production impl in the same file stays red, with or without the test module next to it
    assert_eq!(red(&[(file, outside)], "fs-package").len(), 1);
    assert_eq!(
        red(&[(file, &format!("{inside}{outside}"))], "fs-package").len(),
        1
    );
    // `cfg(not(test))` and a feature are no test scope
    let not_test = "#[cfg(not(test))]\nmod m { impl Verifier for Real {} }\n#[cfg(feature = \"x\")]\nmod n { impl Verifier for Real2 {} }\n";
    assert_eq!(red(&[(file, not_test)], "fs-package").len(), 2);
    // the same file in another crate: red even inside a cfg(test) module
    assert_eq!(red(&[(file, inside)], "fs-module-x").len(), 1);
}

#[test]
fn a_function_pointer_a_qualified_path_and_a_renamed_import_are_not_ways_around() {
    let pointer = "pub fn a() { let f = Verified::by; let _ = f; }\n";
    let qualified = "pub fn a(v: &dyn Verifier) { let _ = <Verified>::by(v);\n let _ = <Verified as X>::by(v);\n let _ = [1].map(Verified::by);\n }\n";
    assert_eq!(red(&[("src/p.rs", pointer)], "fs-module-x").len(), 1);
    assert_eq!(red(&[("src/q.rs", qualified)], "fs-module-x").len(), 3);
    // a rename hides the name from every other form: refused, for the type and for the trait
    let renamed = "use fs_kernel_signing::Verified as V;\nuse fs_kernel_signing::{Verifier as Ver, Other as O};\n";
    assert_eq!(red(&[("src/r.rs", renamed)], "fs-module-x").len(), 2);
    // a plain import and an unrelated rename are fine
    let fine = "use fs_kernel_signing::Verified;\nuse std::fmt::Debug as D;\n";
    assert_eq!(
        red(&[("src/s.rs", fine)], "fs-module-x"),
        Vec::<String>::new()
    );
}

#[test]
fn an_impl_for_a_wrapper_of_the_proof_is_the_same_mint_as_one_for_the_proof() {
    let wrapped = "impl From<u8> for Box<Verified> { fn from(_: u8) -> Self { todo!() } }\nimpl Default for &Verified { fn default() -> Self { todo!() } }\nimpl Default for std::sync::Arc<std::sync::Mutex<Verified>> { fn default() -> Self { todo!() } }\n";
    assert_eq!(red(&[("src/w.rs", wrapped)], "fs-kernel-signing").len(), 3);
}

#[test]
fn a_derive_wrapped_in_cfg_attr_is_a_derive_and_the_family_name_ignores_dash_or_underscore() {
    let plain = "#[cfg_attr(feature = \"serde\", derive(Debug, serde::Deserialize))]\npub struct Verified { d: u8 }\n";
    let nested = "#[cfg_attr(feature = \"a\", cfg_attr(feature = \"b\", derive(Default)))]\npub struct Verified { d: u8 }\n";
    let other = "#[cfg_attr(feature = \"serde\", derive(serde::Deserialize))]\npub struct Other;\n#[cfg_attr(feature = \"x\", doc = \"Default\")]\npub struct Verified { d: u8 }\n";
    assert_eq!(red(&[("src/v.rs", plain)], "fs-kernel-signing").len(), 1);
    assert_eq!(red(&[("src/v.rs", nested)], "fs-kernel-signing").len(), 1);
    assert_eq!(
        red(&[("src/v.rs", other)], "fs-kernel-signing"),
        Vec::<String>::new()
    );
    let mint = "pub fn m(v: &dyn Verifier) { let _ = Verified::by(v, 1, 2); }\n";
    assert_eq!(
        red(&[("src/d.rs", mint)], "fs_signing_openpgp"),
        Vec::<String>::new()
    );
}

#[test]
fn a_type_alias_of_a_sealed_name_is_red_like_a_rename_and_an_underscore_import_is_fine() {
    let alias = "type V = Verified;\ntype W = Box<Verified>;\ntype Pair = (Verified, u8);\ntype Fine = Vec<u8>;\n";
    assert_eq!(red(&[("src/a.rs", alias)], "fs-module-x").len(), 3);
    // the owner crate may name its own type as it likes
    assert_eq!(
        red(&[("src/a.rs", alias)], "fs-kernel-signing"),
        Vec::<String>::new()
    );
    // `as _` brings no name into scope (a trait import for its methods); a rename to a real name is still red
    let ok = "use fs_kernel_signing::Verifier as _;\n";
    let bad = "use fs_kernel_signing::Verifier as Ver;\n";
    assert_eq!(
        red(&[("src/u.rs", ok)], "fs-module-x"),
        Vec::<String>::new()
    );
    assert_eq!(red(&[("src/u.rs", bad)], "fs-module-x").len(), 1);
}

#[test]
fn tuple_and_array_self_types_are_the_same_mint_and_crate_names_compare_by_dash_or_underscore() {
    let tuple = "impl Default for (Verified,) { fn default() -> Self { todo!() } }\nimpl From<u8> for [Verified; 1] { fn from(_: u8) -> Self { todo!() } }\n";
    assert_eq!(red(&[("src/t.rs", tuple)], "fs-kernel-signing").len(), 2);
    // an outside entry for the crate `fs-package` also holds when the crate name is written with underscores
    let mint = "impl Verifier for Real {}\n";
    assert_eq!(
        red(&[("tests/common/mod.rs", mint)], "fs_package"),
        Vec::<String>::new()
    );
}
