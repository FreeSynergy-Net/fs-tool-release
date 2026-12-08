//! Pattern: Arrange-Act-Assert ("not every operator is bad": one test per case that is never flagged and per case that is).

mod support;

use support::*;

/// An interface crate with these files.
fn iface(files: &[(&str, &str)]) -> tempfile::TempDir {
    let mut all = vec![("Cargo.toml", "[package]\nname = \"fs-interfaces\"\n")];
    all.extend_from_slice(files);
    checkout(&all)
}

fn seen(check: &str, lib: &str) -> Vec<String> {
    items(check, &read(&iface(&[("src/lib.rs", lib)]), 1))
}

const SHAPES: [&str; 3] = ["bare-primitive", "decision-shape", "one-decision-place"];

fn never(lib: &str) {
    for check in SHAPES {
        assert_eq!(seen(check, lib), Vec::<String>::new(), "{check}");
    }
}

#[test]
fn never_a_fact_an_object_states_about_itself() {
    never("pub struct S;\nimpl S { pub fn is_empty(&self) -> bool { true }\n pub fn contains(&self, part: &str) -> bool { true }\n pub fn is_expired(&self) -> bool { true } pub fn has_end(&self) -> bool { true } }\npub trait T { fn is_open(&self) -> bool; fn eq(&self, o: &u8) -> bool; fn lt(&self, o: &u8) -> bool; }\n");
    never("pub enum Kind { A, B }\nimpl Kind { pub fn is_a(&self) -> bool { matches!(self, Self::A) }\n pub fn has_b(&self) -> bool { match self { Kind::B => true, _ => false } } }\n");
}

#[test]
fn never_comparisons_and_arithmetic() {
    never("pub struct N(u8);\nfn f(a: &N, b: &N) -> bool { a.0 < b.0 || a.0 + 1 == b.0 }\nfn g(a: &N) -> bool { if a.0 > 1 { true } else { false } }\n");
}

#[test]
fn never_a_closed_set_matched_in_one_place() {
    never("pub enum Kind { A, B }\nfn f(k: Kind) { match k { Kind::A => {} Kind::B => {} } }\n");
}

#[test]
fn never_a_length_or_an_index() {
    never("pub struct S;\nimpl S { pub fn len(&self) -> usize { 0 } pub fn at(&self, index: usize) {} }\n");
}

#[test]
fn flagged_a_policy_answer_even_where_a_name_would_excuse_it() {
    let lib = "pub trait T { fn may_write(&self) -> bool; fn can_edit(&self) -> bool; fn allows(&self) -> bool; fn is_allowed(&self) -> bool; fn cancel(&self) -> bool; }\n";
    let policy = [
        "T::allows->",
        "T::can_edit->",
        "T::is_allowed->",
        "T::may_write->",
    ];
    assert_eq!(seen("decision-shape", lib), policy);
    let bare = seen("bare-primitive", lib);
    assert!(
        policy.iter().all(|p| bare.iter().any(|b| b == p)),
        "{bare:?}"
    );
}

#[test]
fn flagged_a_permission_as_field_parameter_or_own_enum() {
    let lib = "pub struct Command { pub human_only: bool, allowed: bool, pub allowed_names: u8 }\npub enum Said { Yes { allowed: bool } }\npub enum Verdict { Allow, Deny }\npub enum One { Keep, Other }\npub trait T { fn set(&self, human_only: bool); }\nimpl Command { pub fn may(&self) -> Result<bool, ()> { Ok(true) } fn can_hidden(&self) -> bool { true } }\n";
    assert_eq!(
        seen("decision-shape", lib),
        [
            "Command.human_only",
            "Command::may->",
            "Said::Yes.allowed",
            "T::set#human_only",
            "Verdict"
        ]
    );
}

#[test]
fn flagged_the_same_distinction_in_two_places() {
    let lib = "pub enum Kind { A, B }\nfn f(k: &Kind) { match k { Kind::A => {} _ => {} } }\nfn g(k: &Kind) { match k { Kind::B => {} _ => {} } }\n";
    assert_eq!(seen("one-decision-place", lib), ["Kind@f", "Kind@g"]);
}

#[test]
fn flagged_a_set_that_can_grow() {
    let lib = "#[non_exhaustive]\npub enum Route { A, B }\nfn f(r: Route) { match r { Route::A => {} _ => {} } }\n";
    assert_eq!(seen("one-decision-place", lib), ["Route@f"]);
}
