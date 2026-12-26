//! Pattern: none (test). The refusals of wishes and records: unknown keys, unknown kinds, no generator, more than wished, fields and
//! values that do not fit their kind, an id given twice.

mod support;

use fs_tool_samples::limits::reason;
use fs_tool_samples::{
    read_wishes, MakeError, NoGenerator, RecordMaker, SampleRecord, SheetKind, Value, Wish,
};
use support::{complete, made_with, one, reason_of, sound_sheet, sounds, text, wish, FakeMaker};

#[test]
fn an_unknown_key_of_sample_is_refused() {
    let description = text("sound/description.toml")
        .replace("seed = 1", "seed = 1\nnow = \"2026-12-25T10:00:00Z\"");
    let refused = read_wishes(&description, &sound_sheet()).expect_err("refused");
    assert_eq!(
        (refused.reason(), refused.detail()),
        (reason::WISH_UNKNOWN, "sample.now")
    );
}

#[test]
fn an_unknown_key_of_a_wish_is_refused() {
    let description =
        text("sound/description.toml").replace("count = 4", "count = 4\ncolour = \"red\"");
    let refused = read_wishes(&description, &sound_sheet()).expect_err("refused");
    assert_eq!(
        (refused.reason(), refused.detail()),
        (reason::WISH_UNKNOWN, "sample.set.colour")
    );
}

#[test]
fn a_wish_for_a_type_the_sheet_lacks_is_refused() {
    let description =
        text("sound/description.toml").replace("count = 4", "count = 4\ntype = \"Song\"");
    assert_eq!(
        reason_of(read_wishes(&description, &sound_sheet())),
        reason::WISH_KIND
    );
    let missing = text("sound/description.toml").replace("source = 1", "source = 9");
    assert_eq!(
        reason_of(read_wishes(&missing, &sound_sheet())),
        reason::WISH_KIND
    );
}

#[test]
fn the_command_refuses_every_wish_while_no_generator_is_wired() {
    assert_eq!(
        reason_of(made_with(&NoGenerator, &[wish("sounds", 1)])),
        reason::NO_GENERATOR
    );
}

/// A maker that gives every record it has, whatever the wish asks for.
struct Eager;

impl RecordMaker for Eager {
    fn records(&self, _kind: &SheetKind, _wish: &Wish) -> Result<Vec<SampleRecord>, MakeError> {
        Ok(sounds())
    }
}

#[test]
fn a_maker_that_gives_more_than_wished_is_refused() {
    assert_eq!(
        reason_of(made_with(&Eager, &[wish("sounds", 2)])),
        reason::MORE_THAN_WISHED
    );
}

#[test]
fn fields_the_kind_lacks_or_the_host_writes_are_refused() {
    let base = || complete("Door bell");
    assert_eq!(
        reason_of(one(base().with("colour", Value::text("red")))),
        reason::FIELD_UNKNOWN
    );
    assert_eq!(
        reason_of(one(base().with("id", Value::text("x")))),
        reason::FIELD_UNKNOWN
    );
    assert_eq!(
        reason_of(one(base().with("published", Value::text("2026-01-01")))),
        reason::FIELD_READ_ONLY
    );
}

#[test]
fn values_that_do_not_fit_their_field_are_refused() {
    let base = || complete("Door bell");
    let two = Value::List(vec![Value::text("a"), Value::text("b")]);
    assert_eq!(
        reason_of(one(base().with("name", two))),
        reason::VALUE_SHAPE
    );
    let nested = Value::List(vec![Value::List(vec![Value::text("a")])]);
    assert_eq!(
        reason_of(one(base().with("labels", nested))),
        reason::VALUE_SHAPE
    );
}

#[test]
fn two_records_with_one_id_are_refused() {
    let records = vec![complete("Door bell"), complete("door  BELL")];
    assert_eq!(
        reason_of(made_with(&FakeMaker { records }, &[wish("sounds", 2)])),
        reason::ID_TWICE
    );
}

#[test]
fn a_record_without_its_required_fields_is_refused() {
    let refused = one(SampleRecord::new("Door bell")).expect_err("refused");
    assert_eq!(
        (refused.reason(), refused.detail()),
        (reason::REQUIRED_MISSING, "sounds.content")
    );
}

#[test]
fn a_file_name_that_could_leave_the_samples_folder_is_refused() {
    for name in ["sub/bell.opus", "sub\\bell.opus", "..bell.opus"] {
        let record = complete("Door bell").with("description", Value::File(name.to_owned()));
        let refused = one(record).expect_err("refused");
        assert_eq!(
            (refused.reason(), refused.detail()),
            (reason::FILE_NAME, "sounds.description"),
            "{name}"
        );
    }
}
