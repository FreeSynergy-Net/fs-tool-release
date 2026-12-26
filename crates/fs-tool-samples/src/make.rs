//! Pattern: Template Method (the fixed steps of the make: bound the wishes, ask the maker per wish, check every record against its kind,
//! give it its stable id, group by kind, write, bound the output). The same input gives the same bytes: no clock, no chance, fixed order.

use std::collections::BTreeMap;

use crate::limits::{reason, OUTPUT_MAX, RECORDS_PER_KIND_MAX, WISHES_MAX};
use crate::rules::{field_fault, file_name_refused, missing_required, Fault};
use crate::write::{write, Made};
use crate::{ids, MakeError, RecordMaker, SampleRecord, Sheet, SheetKind, Value, Wish};

/// Everything the make step reads: the sheet, the wishes for this module, the sample people and the maker of records.
pub struct MakeInput<'a> {
    /// The module sheet.
    pub sheet: &'a Sheet,
    /// The wishes for this module, in description order.
    pub wishes: &'a [Wish],
    /// The sample people of the set (`people = [..]`); empty: the file names none.
    pub people: &'a [String],
    /// Where the records of a wish come from.
    pub maker: &'a dyn RecordMaker,
}

fn checked(kind: &SheetKind, record: &SampleRecord) -> Result<(), MakeError> {
    for (name, value) in &record.fields {
        let place = || format!("{}.{name}", kind.key);
        if matches!(value, Value::File(file) if file_name_refused(file)) {
            return Err(MakeError::new(reason::FILE_NAME, place()));
        }
        if kind.field(name).is_some_and(|f| f.read_only) && name != "id" {
            return Err(MakeError::new(reason::FIELD_READ_ONLY, place()));
        }
        match field_fault(kind, name, value) {
            None => {}
            Some(Fault::Unknown) => return Err(MakeError::new(reason::FIELD_UNKNOWN, place())),
            Some(_) => return Err(MakeError::new(reason::VALUE_SHAPE, place())),
        }
    }
    if let Some(field) = missing_required(kind, &|name| record.fields.contains_key(name)).first() {
        return Err(MakeError::new(
            reason::REQUIRED_MISSING,
            format!("{}.{}", kind.key, field.name),
        ));
    }
    Ok(())
}

/// The text of the `samples.toml` of `input`, byte-stable: kinds in sheet order, records ordered by id, fields in sheet order.
///
/// # Errors
/// `samples.too-many-wishes`, `samples.wish-kind` (a wish for a kind the sheet lacks), what the maker refuses, `samples.more-than-wished`,
/// `samples.too-many-records`, `samples.field-unknown`, `samples.field-read-only`, `samples.value-shape`, `samples.required-missing`, `samples.file-name`, `samples.id-twice`,
/// `samples.output-too-large`.
pub fn make(input: &MakeInput<'_>) -> Result<String, MakeError> {
    if input.wishes.len() > WISHES_MAX {
        return Err(MakeError::new(
            reason::TOO_MANY_WISHES,
            input.wishes.len().to_string(),
        ));
    }
    let mut by_kind: BTreeMap<&str, BTreeMap<String, SampleRecord>> = BTreeMap::new();
    for wish in input.wishes {
        let kind = input
            .sheet
            .kind(&wish.kind)
            .ok_or_else(|| MakeError::new(reason::WISH_KIND, wish.kind.as_str()))?;
        let records = input.maker.records(kind, wish)?;
        if u32::try_from(records.len()).map_or(true, |n| n > wish.count) {
            return Err(MakeError::new(
                reason::MORE_THAN_WISHED,
                format!("{}: {} of {}", kind.key, records.len(), wish.count),
            ));
        }
        let held = by_kind.entry(kind.key.as_str()).or_default();
        for record in records {
            checked(kind, &record)?;
            let id = ids::record_id(&kind.key, &record.name);
            if held.contains_key(&id) {
                return Err(MakeError::new(
                    reason::ID_TWICE,
                    format!("{}.{id}", kind.key),
                ));
            }
            held.insert(id, record);
        }
        if held.len() > RECORDS_PER_KIND_MAX {
            return Err(MakeError::new(
                reason::TOO_MANY_RECORDS,
                format!("{}: {}", kind.key, held.len()),
            ));
        }
    }
    let made: Vec<Made<'_>> = input
        .sheet
        .kinds
        .iter()
        .filter_map(|kind| {
            by_kind
                .get(kind.key.as_str())
                .map(|records| (kind, records))
        })
        .collect();
    let text = write(input.sheet, input.people, &made);
    if text.len() > OUTPUT_MAX {
        return Err(MakeError::new(
            reason::OUTPUT_TOO_LARGE,
            format!("{} bytes", text.len()),
        ));
    }
    Ok(text)
}
