//! Pattern: Arrange-Act-Assert (the wasm32 gate, the data: rules of the file, unknown keys, the ratchet against the base).

use fs_tool_ci::wasm_check::Data;

const GOOD: &str = "exception_ceiling = 1\npending_ceiling = 1\ntokens = [\"libc::\", \"std::process::\", \"/proc\", \"std::fs::\"]\n[[crate]]\nrepo = \"r\"\npackage = \"a\"\nreason = \"x\"\n[[crate]]\nrepo = \"r\"\npackage = \"b\"\nreason = \"x\"\n[[exception]]\nrepo = \"r\"\npackage = \"b\"\nreason = \"y\"\nowner = \"C1\"\nticket = \"t\"\n";

#[test]
fn w1_good_data_parses_and_knows_its_exception() {
    let d = Data::parse(GOOD).expect("parse");
    assert!(d.is_exception("r", "b"));
    assert!(!d.is_exception("r", "a"));
}

#[test]
fn w2_data_rules_refuse() {
    let no_owner = GOOD.replace("owner = \"C1\"", "owner = \" \"");
    assert!(Data::parse(&no_owner).is_err());
    let unlisted = GOOD.replace(
        "package = \"b\"\nreason = \"y\"",
        "package = \"zz\"\nreason = \"y\"",
    );
    assert!(Data::parse(&unlisted).is_err());
    let over = GOOD.replace("exception_ceiling = 1", "exception_ceiling = 0");
    assert!(Data::parse(&over).expect_err("ceiling").contains("ceiling"));
    let twice = format!("{GOOD}[[crate]]\nrepo = \"r\"\npackage = \"a\"\nreason = \"x\"\n");
    assert!(Data::parse(&twice).is_err());
}

#[test]
fn w3_the_real_data_file_is_valid() {
    Data::parse(include_str!("../../../data/wasm-crates.toml")).expect("real data");
}

#[test]
fn w15_unknown_keys_and_tables_are_refused() {
    assert!(Data::parse(&GOOD.replace("[[crate]]", "[[crates]]")).is_err());
    assert!(Data::parse(&GOOD.replace("reason = \"y\"", "reason = \"y\"\nextra = 1")).is_err());
    assert!(Data::parse(&GOOD.replace("tokens = [", "tokenz = [")).is_err());
}

#[test]
fn w16_ratchet_against_the_base() {
    let base = Data::parse(GOOD).expect("base");
    let same = Data::parse(GOOD).expect("same");
    assert!(same.ratchet_against(&base).is_ok());
    let raised = Data::parse(&GOOD.replace("exception_ceiling = 1", "exception_ceiling = 3"))
        .expect("raised");
    assert!(raised.ratchet_against(&base).is_err());
    let fewer_tokens = Data::parse(&GOOD.replace("\"/proc\", ", "")).expect("fewer");
    assert!(fewer_tokens.ratchet_against(&base).is_err());
    let no_exception = Data::parse(&GOOD.replace("[[exception]]\nrepo = \"r\"\npackage = \"b\"\nreason = \"y\"\nowner = \"C1\"\nticket = \"t\"\n", "")).expect("none");
    assert!(
        no_exception.ratchet_against(&base).is_ok(),
        "fewer exceptions is allowed"
    );
    assert!(
        base.ratchet_against(&no_exception).is_err(),
        "a new exception is refused"
    );
}

#[test]
fn w22_the_ratchet_refuses_a_dropped_or_moved_listed_package() {
    let base = Data::parse(GOOD).expect("base");
    let moved = Data::parse(&GOOD.replacen(
        "repo = \"r\"\npackage = \"a\"",
        "repo = \"other\"\npackage = \"a\"",
        1,
    ))
    .expect("moved");
    assert!(moved
        .ratchet_against(&base)
        .expect_err("moved")
        .contains("dropped or moved"));
}

#[test]
fn w26_pending_needs_an_owner_and_stays_under_its_ceiling_that_only_shrinks() {
    let pending = GOOD.replacen(
        "package = \"a\"\nreason = \"x\"",
        "package = \"a\"\nreason = \"x\"\npending = \"index\"\npending_owner = \"C7\"",
        1,
    );
    assert!(Data::parse(&pending).is_ok());
    let no_owner = pending.replace("pending_owner = \"C7\"\n", "");
    assert!(Data::parse(&no_owner)
        .expect_err("owner")
        .contains("pending_owner"));
    let over = pending.replace("pending_ceiling = 1", "pending_ceiling = 0");
    assert!(Data::parse(&over)
        .expect_err("ceiling")
        .contains("pending ceiling"));
    let base = Data::parse(&pending).expect("base");
    let raised = Data::parse(&pending.replace("pending_ceiling = 1", "pending_ceiling = 3"))
        .expect("raised");
    assert!(raised
        .ratchet_against(&base)
        .expect_err("raise")
        .contains("pending ceiling"));
}
