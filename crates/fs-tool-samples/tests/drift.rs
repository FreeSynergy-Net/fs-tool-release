//! Pattern: none (test). The drift check of `--check`: the golden file is in order, a missing file and one edited value are drift with
//! the first line that differs.

mod support;

use fs_tool_samples::{check, read_wishes, Drift, MakeInput};
use support::{sound_sheet, text, FakeMaker};

fn drift_of(existing: Option<&str>) -> Drift {
    let sheet = sound_sheet();
    let wishes = read_wishes(&text("sound/description.toml"), &sheet).expect("wishes");
    let maker = FakeMaker::sounds();
    let input = MakeInput {
        sheet: &sheet,
        wishes: &wishes,
        people: &[],
        maker: &maker,
    };
    check(existing, &input).expect("checked")
}

#[test]
fn the_golden_file_is_in_order() {
    assert_eq!(drift_of(Some(&text("sound/samples.toml"))), Drift::Same);
}

#[test]
fn no_file_is_drift() {
    assert_eq!(drift_of(None), Drift::Missing);
}

#[test]
fn one_edited_value_is_drift_at_its_line() {
    let edited = text("sound/samples.toml").replace(
        "licence = \"CC0-1.0\"\ncontent = \"Short melody",
        "licence = \"CC-BY-4.0\"\ncontent = \"Short melody",
    );
    assert_ne!(edited, text("sound/samples.toml"), "the edit took place");
    assert_eq!(
        drift_of(Some(&edited)),
        Drift::Changed {
            line: 35,
            wanted: "licence = \"CC0-1.0\"".to_owned(),
            found: "licence = \"CC-BY-4.0\"".to_owned(),
        }
    );
}

#[test]
fn a_shorter_file_is_drift_past_its_end() {
    let golden = text("sound/samples.toml");
    let cut = golden.lines().take(3).collect::<Vec<_>>().join("\n");
    let Drift::Changed { line, found, .. } = drift_of(Some(&cut)) else {
        panic!("drift expected");
    };
    assert_eq!((line, found.as_str()), (4, ""));
}
