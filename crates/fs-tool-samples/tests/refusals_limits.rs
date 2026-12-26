//! Pattern: none (test). Every limit of the make step is refused by name, never cut: sheet, description, wishes, records per kind, output.

mod support;

use std::cell::Cell;

use fs_tool_samples::limits::{
    reason, DESCRIPTION_TEXT_MAX, OUTPUT_MAX, RECORDS_PER_KIND_MAX, SHEET_TEXT_MAX, WISHES_MAX,
};
use fs_tool_samples::{
    read_wishes, MakeError, NoGenerator, RecordMaker, SampleRecord, Sheet, SheetKind, Value, Wish,
};
use support::{made_with, reason_of, sound_sheet, text, wish, FakeMaker};

#[test]
fn a_sheet_above_its_limit_is_refused() {
    let big = format!(
        "{}{}",
        text("sound/catalog/commands.json"),
        " ".repeat(SHEET_TEXT_MAX)
    );
    assert_eq!(
        reason_of(Sheet::from_catalog(&big)),
        reason::SHEET_TOO_LARGE
    );
}

#[test]
fn a_sheet_the_host_would_not_read_is_refused() {
    assert_eq!(
        reason_of(Sheet::from_catalog("{\"kinds\": []}")),
        reason::SHEET_UNREADABLE
    );
}

#[test]
fn a_description_above_its_limit_is_refused() {
    let big = format!(
        "{}\n#{}",
        text("sound/description.toml"),
        "x".repeat(DESCRIPTION_TEXT_MAX)
    );
    assert_eq!(
        reason_of(read_wishes(&big, &sound_sheet())),
        reason::DESCRIPTION_TOO_LARGE
    );
}

#[test]
fn more_wishes_than_the_limit_are_refused() {
    let wishes = vec![wish("sounds", 0); WISHES_MAX + 1];
    assert_eq!(
        reason_of(made_with(&NoGenerator, &wishes)),
        reason::TOO_MANY_WISHES
    );
}

#[test]
fn a_wish_for_more_records_than_the_limit_is_refused() {
    let description = text("sound/description.toml").replace(
        "count = 4",
        &format!("count = {}", RECORDS_PER_KIND_MAX + 1),
    );
    assert_eq!(
        reason_of(read_wishes(&description, &sound_sheet())),
        reason::TOO_MANY_RECORDS
    );
}

#[test]
fn more_records_of_one_kind_than_the_limit_are_refused() {
    let half = u32::try_from(RECORDS_PER_KIND_MAX).expect("fits");
    let maker = Following { next: Cell::new(0) };
    // two wishes, each within the limit, together above it
    let refused = made_with(&maker, &[wish("sounds", half), wish("sounds", half)]);
    assert_eq!(reason_of(refused), reason::TOO_MANY_RECORDS);
}

/// A maker that never repeats a record: each call goes on where the last one stopped.
struct Following {
    next: Cell<usize>,
}

impl RecordMaker for Following {
    fn records(&self, _kind: &SheetKind, wish: &Wish) -> Result<Vec<SampleRecord>, MakeError> {
        let start = self.next.get();
        let count = usize::try_from(wish.count).expect("count");
        self.next.set(start + count);
        Ok((start..start + count)
            .map(|n| SampleRecord::new(&format!("sound {n}")))
            .collect())
    }
}

#[test]
fn an_output_above_its_limit_is_refused() {
    let long = "x".repeat(OUTPUT_MAX / RECORDS_PER_KIND_MAX + 1);
    let records = (0..RECORDS_PER_KIND_MAX)
        .map(|n| SampleRecord::new(&format!("sound {n}")).with("name", Value::text(&long)))
        .collect();
    let count = u32::try_from(RECORDS_PER_KIND_MAX).expect("fits");
    assert_eq!(
        reason_of(made_with(&FakeMaker { records }, &[wish("sounds", count)])),
        reason::OUTPUT_TOO_LARGE
    );
}
