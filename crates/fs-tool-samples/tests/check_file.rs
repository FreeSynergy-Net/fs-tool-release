//! Pattern: none (test). `samples.check` over an existing sample file and the sound sheet: the golden file is taken, and one row per rule
//! of the object host's reader, each naming the place and the fix.

mod support;

use std::path::{Path, PathBuf};

use fs_tool_samples::limits::OUTPUT_MAX;
use fs_tool_samples::{audit, Finding};
use support::{sound_sheet, text};

fn files(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("samples-check")
        .join(name);
    drop(std::fs::remove_dir_all(&dir));
    std::fs::create_dir_all(&dir).expect("folder");
    dir
}

fn faults(file: &str) -> Vec<Finding> {
    audit(file, &sound_sheet(), &files("none"))
}

fn one(file: &str) -> String {
    let all = faults(file);
    assert_eq!(all.len(), 1, "{all:#?}");
    all.first().map_or_else(String::new, ToString::to_string)
}

/// A valid sound record with `extra` lines.
fn record(extra: &str) -> String {
    format!("[[sounds]]\nid = \"a\"\nname = \"A\"\ncontent = \"A audio\"\nencodingFormat = \"audio/ogg\"\n{extra}\n")
}

#[test]
fn the_golden_file_is_taken() {
    assert_eq!(faults(&text("sound/samples.toml")), Vec::new());
}

#[test]
fn a_file_above_one_mebibyte_is_refused() {
    let big = format!("{}#{}", record(""), "x".repeat(OUTPUT_MAX));
    assert!(one(&big).contains("more than 1048576"));
}

#[test]
fn a_file_that_is_no_toml_is_refused() {
    assert!(one("[[sounds]\n").contains("no TOML"));
}

#[test]
fn a_source_of_another_module_is_refused() {
    let line = one(&format!("source = \"picture.sample\"\n{}", record("")));
    assert!(
        line.contains("fix: write `source = \"sound.sample\"`"),
        "{line}"
    );
}

#[test]
fn people_of_no_shape_are_refused() {
    assert!(one(&format!("people = 3\n{}", record(""))).contains("`people` is no name"));
}

#[test]
fn a_table_that_is_no_kind_key_names_the_kind_key() {
    let line = one(&record("").replace("[[sounds]]", "[[sound]]"));
    assert_eq!(line, "table `sound`, table `sound` is not a kind key of the sheet; fix: the kind key is `sounds`: write `[[sounds]]`");
}

#[test]
fn a_table_that_is_no_list_of_records_is_refused() {
    assert!(one("sounds = 1\n").contains("no list of records"));
}

#[test]
fn a_record_without_id_gets_its_id_as_fix() {
    let line = one(&record("")
        .replace("id = \"a\"\n", "")
        .replace("\"A\"", "\"Door bell\""));
    assert_eq!(line, "table `sounds`, record 1 (no id), the record has no `id`; fix: add `id = \"sounds-door-bell\"`");
}

#[test]
fn an_id_used_twice_is_refused() {
    let line = one(&format!("{}{}", record(""), record("")));
    assert!(
        line.starts_with("table `sounds`, record 2 (id `a`), the id `a` is used twice"),
        "{line}"
    );
}

#[test]
fn an_unknown_field_names_the_nearest_field_or_the_fields() {
    assert!(one(&record("license = \"CC0-1.0\"")).ends_with(
        "field `license` is not a field of the kind `sounds`; fix: rename it to `licence`"
    ));
    assert!(one(&record("kind = \"Photograph\""))
        .contains("fix: remove it; the fields of `sounds` are `name`"));
}

#[test]
fn several_values_in_a_single_field_are_refused() {
    assert!(one(&record("licence = [\"a\", \"b\"]")).contains("holds one value"));
}

#[test]
fn a_language_table_on_a_field_that_is_no_text_object_is_refused() {
    let line = one(&record(
        "description = { en = \"Birds.\", de = \"Vögel.\" }",
    ));
    assert!(
        line.contains("(multilineText) takes no table of languages")
            && line.ends_with("fix: write one text: `description = \"Birds.\"`"),
        "{line}"
    );
}

#[test]
fn parts_on_a_field_that_is_not_owned_are_refused() {
    assert!(one(&record("labels = [{ a = \"b\" }]")).contains("is not an owned field"));
}

#[test]
fn a_value_of_no_shape_is_refused() {
    assert!(one(&record("labels = [[\"a\"]]")).contains("no shape the host reads"));
}

#[test]
fn a_missing_required_field_is_refused() {
    let line = one(&record("").replace("encodingFormat = \"audio/ogg\"\n", ""));
    assert!(
        line.ends_with(
            "the required field `encodingFormat` (mediaType) is missing; fix: add `encodingFormat`"
        ),
        "{line}"
    );
}

#[test]
fn a_named_file_is_confined_bounded_and_refused_while_the_host_stores_no_bytes() {
    let dir = files("blob");
    let samples = dir.join("samples");
    std::fs::create_dir_all(&samples).expect("samples");
    std::fs::write(samples.join("bell.opus"), b"x").expect("file");
    std::fs::File::create(samples.join("big.opus"))
        .and_then(|f| f.set_len((8 << 20) + 1))
        .expect("big");
    let lines = |file: &str| -> Vec<String> {
        audit(
            &record(&format!("description = {{ file = \"{file}\" }}")),
            &sound_sheet(),
            &samples,
        )
        .iter()
        .map(ToString::to_string)
        .collect()
    };
    let present = lines("bell.opus");
    assert_eq!(present.len(), 1, "{present:#?}");
    assert!(present.iter().all(|l| l.contains("cannot store bytes yet")));
    assert!(lines("gone.opus")
        .iter()
        .any(|l| l.contains("`samples/gone.opus` does not exist")));
    assert!(lines("../bell.opus")
        .iter()
        .any(|l| l.contains("may leave it")));
    for name in ["sub/bell.opus", "sub\\\\bell.opus"] {
        assert!(
            lines(name).iter().any(|l| l.contains("no plain name")),
            "{name}"
        );
    }
    assert!(lines("big.opus")
        .iter()
        .any(|l| l.contains("more than 8388608")));
}

#[test]
fn every_fault_is_named_at_once() {
    let file = format!(
        "source = \"x.sample\"\n{}",
        record("license = \"a\"\nkind = \"b\"").replace("[[sounds]]", "[[sound]]")
    );
    assert_eq!(faults(&file).len(), 4);
}
