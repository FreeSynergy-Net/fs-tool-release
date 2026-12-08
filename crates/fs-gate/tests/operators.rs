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

/// `as_str`, `parse` and `Display` in the enum's own impls are one place; one match outside is the second.
#[test]
fn the_impls_of_an_enum_are_one_place() {
    let own = "pub enum Kind { A, B }\nimpl Kind {\n fn code(&self) { match self { Self::A => {} Self::B => {} } }\n fn read(k: Kind) { match k { Kind::A | Kind::B => {} } }\n}\nimpl std::fmt::Display for Kind {\n fn fmt(&self) { match self { Self::A => {} Self::B => {} } }\n}\n";
    never(own);
    let outside =
        format!("{own}fn f(k: Kind) {{ match k {{ Kind::A => {{}} Kind::B => {{}} }} }}\n");
    assert_eq!(
        seen("one-decision-place", &outside),
        [
            "Kind@Kind::code",
            "Kind@Kind::fmt",
            "Kind@Kind::read",
            "Kind@f"
        ]
    );
}

#[test]
fn never_a_test_for_one_variant() {
    never("pub enum Kind { A, B }\nfn f(k: &Kind) -> bool { matches!(k, Kind::A) }\nfn g(k: &Kind) -> bool { matches!(k, Kind::A) }\nfn h(k: &Kind) { match k { Kind::B => {} _ => {} } }\n");
}

/// A fact about itself over two variants is still no place of decision.
#[test]
fn never_a_fact_beside_one_decision() {
    never("pub enum Kind { A, B, C }\nimpl Kind { pub fn is_early(&self) -> bool { matches!(self, Self::A | Self::B) } }\nfn f(k: Kind) { match k { Kind::A => {} Kind::B => {} _ => {} } }\n");
}

#[test]
fn never_a_range_check_excused_by_its_place_only() {
    let lib = "pub struct Count; impl Count { pub fn allows(&self) -> bool { true } }\npub struct Scheme; impl Scheme { pub fn allows(&self) -> bool { true } }\npub struct Ui; impl Ui { pub fn can_go_back(&self) -> bool { true } }\n";
    assert_eq!(seen("decision-shape", lib), ["Scheme::allows->"]);
}

#[test]
fn never_the_further_fact_words() {
    never("pub struct S; impl S { pub fn knows(&self, n: &str) -> bool { true } pub fn holds(&self, n: u8) -> bool { true } pub fn includes(&self, n: u8) -> bool { true } pub fn covers(&self, n: u8) -> bool { true } pub fn admits(&self, n: u8) -> bool { true } pub fn matches(&self, n: u8) -> bool { true } pub fn starts_with(&self, n: &str) -> bool { true } pub fn ends_with(&self, n: &str) -> bool { true } }\n");
    assert_eq!(
        seen(
            "bare-primitive",
            "pub struct S; impl S { pub fn accepts(&self) -> bool { true } }\n"
        ),
        ["S::accepts->"]
    );
}

/// The shipped profile excuses what the review decided, by place where the name alone would excuse too much.
#[test]
fn the_shipped_report_profile_excuses_what_was_decided() {
    use fs_gate::names::{AllowedName, ProfileName};
    use fs_gate::profile::{self, Profiles};
    let all = Profiles::parse(profile::EMBEDDED, &ids()).unwrap();
    let report = all.named(&ProfileName("report".into())).unwrap();
    let excused = |check: &str, name: &str| {
        let allowed = report.allowed(fs_gate::check::Check::id(&support::check(check)));
        allowed.excuse(&AllowedName(name.into())).is_some()
    };
    assert!(excused("one-decision-place", "Error"));
    assert!(excused("decision-shape", "forms::Count::allows->"));
    assert!(excused("decision-shape", "can_hide"));
    assert!(!excused("decision-shape", "allows"));
    assert!(!excused("decision-shape", "can_edit"));
    assert!(excused("bare-primitive", "as_str") && excused("bare-primitive", "parse"));
}

#[test]
fn never_a_length_or_an_index() {
    never("pub struct S;\nimpl S { pub fn len(&self) -> usize { 0 } pub fn at(&self, index: usize) {} }\n");
}

#[test]
fn flagged_a_policy_answer_once_even_where_a_name_would_excuse_it() {
    let lib = "pub trait T { fn may_write(&self) -> bool; fn can_edit(&self) -> bool; fn allows(&self) -> bool; fn is_allowed(&self) -> bool; fn cancel(&self) -> bool; }\n";
    let policy = [
        "T::allows->",
        "T::can_edit->",
        "T::is_allowed->",
        "T::may_write->",
    ];
    assert_eq!(seen("decision-shape", lib), policy);
    // owned by decision-shape: not listed a second time
    assert_eq!(seen("bare-primitive", lib), ["T::cancel->"]);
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
    let lib = "pub enum Kind { A, B }\nfn f(k: &Kind) { match k { Kind::A => {} Kind::B => {} } }\nfn g(k: &Kind) -> bool { matches!(k, Kind::A | Kind::B) }\n";
    assert_eq!(seen("one-decision-place", lib), ["Kind@f", "Kind@g"]);
}

#[test]
fn never_a_non_exhaustive_enum_matched_once() {
    never("#[non_exhaustive]\npub enum Route { A, B }\nfn f(r: Route) { match r { Route::A => {} Route::B => {} } }\n");
}
