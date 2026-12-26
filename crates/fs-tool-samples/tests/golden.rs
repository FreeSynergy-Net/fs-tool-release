//! Pattern: none (test). The make step over the sound fixture: the golden file, the same bytes twice, the shape of the host's reader,
//! stable ids, the wishes of another module left out, and the empty file of a module without wishes.

mod support;

use fs_tool_samples::{make, read_wishes, record_id, MakeInput, NoGenerator, HEAD};
use support::{host_shape, sound_sheet, text, FakeMaker};

fn made() -> String {
    let sheet = sound_sheet();
    let wishes = read_wishes(&text("sound/description.toml"), &sheet).expect("wishes");
    let maker = FakeMaker::sounds();
    make(&MakeInput {
        sheet: &sheet,
        wishes: &wishes,
        people: &[],
        maker: &maker,
    })
    .expect("made")
}

#[test]
fn the_sound_sheet_gives_the_golden_file() {
    assert_eq!(made(), text("sound/samples.toml"));
}

#[test]
fn the_same_input_gives_the_same_bytes_twice() {
    assert_eq!(made().as_bytes(), made().as_bytes());
}

#[test]
fn the_output_reads_with_the_rules_of_the_host() {
    let counts = host_shape(&made()).expect("host shape");
    assert_eq!(counts.get("sounds"), Some(&4), "{counts:?}");
    assert_eq!(counts.len(), 1, "{counts:?}");
}

#[test]
fn only_the_wishes_of_this_module_are_taken() {
    let sheet = sound_sheet();
    let wishes = read_wishes(&text("sound/description.toml"), &sheet).expect("wishes");
    assert_eq!(wishes.len(), 1);
    let first = wishes.first().expect("one wish");
    assert_eq!((first.kind.as_str(), first.count), ("sounds", 4));
    assert_eq!(
        first.row.get("seed").and_then(toml::Value::as_integer),
        Some(1)
    );
}

#[test]
fn ids_come_from_kind_and_name_only() {
    assert_eq!(
        record_id("sounds", "Rain on a tin roof"),
        "sounds-rain-on-a-tin-roof"
    );
    assert_eq!(record_id("sounds", "  Door -- bell! "), "sounds-door-bell");
    let other = record_id("sounds", "鳥の声");
    assert_eq!(other, record_id("sounds", "鳥の声"));
    assert!(
        other.starts_with("sounds-") && other.len() == "sounds-".len() + 16,
        "{other}"
    );
    assert_ne!(other, record_id("sounds", "雨の音"));
}

#[test]
fn a_module_without_wishes_gets_the_empty_file() {
    let sheet = sound_sheet();
    let text = make(&MakeInput {
        sheet: &sheet,
        wishes: &[],
        people: &[],
        maker: &NoGenerator,
    })
    .expect("made");
    assert_eq!(text, format!("{HEAD}source = \"sound.sample\"\n"));
    assert_eq!(host_shape(&text).expect("host shape").len(), 0);
}

#[test]
fn people_are_written_when_given() {
    let sheet = sound_sheet();
    let people = vec!["ann".to_owned(), "bo".to_owned()];
    let text = make(&MakeInput {
        sheet: &sheet,
        wishes: &[],
        people: &people,
        maker: &NoGenerator,
    })
    .expect("made");
    assert!(text.ends_with("people = [\"ann\", \"bo\"]\n"), "{text}");
    host_shape(&text).expect("host shape");
}
