//! Pattern: Arrange-Act-Assert (the extra list file: byte-equal round trip, sorted entries, and the shape of every field when it is read).

use fs_tool_index_generator::{parse_additions_file, render_additions_file, Additions, ExtraRow};

mod support_extra;

use support_extra::*;

fn render_extra_file(source: &str, freeze: &str, rows: &[ExtraRow]) -> Result<String, String> {
    render_additions_file(&Additions {
        source: source.into(),
        freeze: freeze.into(),
        old_index: rows.to_vec(),
        attested: Vec::new(),
    })
}

fn parse_extra_file(text: &str) -> Result<(String, String, Vec<ExtraRow>), String> {
    let a = parse_additions_file(text)?;
    Ok((a.source, a.freeze, a.old_index))
}

#[test]
fn e9_the_file_round_trips_byte_equal_and_is_sorted() {
    let mut second = row();
    second.name = "fs-aaa".into();
    let text = render_extra_file(SOURCE, FREEZE, &[row(), second.clone()]).unwrap();
    assert!(
        text.starts_with(&format!(
            "# source: fs-crates commit {SOURCE}\n# freeze: fs-crates commit {FREEZE}\n"
        )),
        "{text}"
    );
    let (source, freeze, rows) = parse_extra_file(&text).unwrap();
    assert_eq!((source.as_str(), freeze.as_str()), (SOURCE, FREEZE));
    assert_eq!(rows[0], second, "sorted by name and version");
    assert_eq!(render_extra_file(&source, &freeze, &rows).unwrap(), text);
}

#[test]
fn e10_a_file_that_is_not_sorted_or_has_no_headers_or_misses_a_field_is_refused() {
    let text = render_extra_file(SOURCE, FREEZE, &[row()]).unwrap();
    assert!(parse_extra_file(&text.replace("# freeze", "# frozen")).is_err());
    assert!(parse_extra_file(&text.replace("reason = ", "why = ")).is_err());
    let mut second = row();
    second.name = "fs-aaa".into();
    let both = render_extra_file(SOURCE, FREEZE, &[row(), second]).unwrap();
    // swap the two entries by hand: the order is part of the file
    let (head, rest) = both.split_once("[[addition]]").unwrap();
    let parts: Vec<&str> = rest.split("[[addition]]").collect();
    let swapped = format!("{head}[[addition]]{}[[addition]]{}", parts[1], parts[0]);
    assert!(parse_extra_file(&swapped).is_err());
}

fn rendered_with(change: impl Fn(&str) -> String) -> String {
    change(&render_extra_file(SOURCE, FREEZE, &[row()]).unwrap())
}

#[test]
fn e12_every_field_of_a_row_is_checked_in_its_shape_when_the_file_is_read() {
    let upper = MIDDLE.to_uppercase();
    for (what, bad) in [
        (
            "index_commit uppercase",
            rendered_with(|t| t.replace(MIDDLE, &upper)),
        ),
        (
            "index_commit short",
            rendered_with(|t| t.replace(MIDDLE, "1336b9f5")),
        ),
        (
            "index_commit an option",
            rendered_with(|t| t.replace(MIDDLE, "--output=x")),
        ),
        (
            "index_commit a ref name",
            rendered_with(|t| t.replace(MIDDLE, "main")),
        ),
        ("sha256 short", rendered_with(|t| t.replace(SUM, "abcd"))),
        (
            "sha256 uppercase",
            rendered_with(|t| t.replace(SUM, &SUM.to_uppercase())),
        ),
        (
            "name a path",
            rendered_with(|t| t.replace("\"fs-kernel-scene-stage\"", "\"../x\"")),
        ),
        (
            "name with a slash",
            rendered_with(|t| t.replace("\"fs-kernel-scene-stage\"", "\"a/b\"")),
        ),
        (
            "name dot-leading",
            rendered_with(|t| t.replace("\"fs-kernel-scene-stage\"", "\".x\"")),
        ),
        (
            "name an option",
            rendered_with(|t| t.replace("\"fs-kernel-scene-stage\"", "\"--x\"")),
        ),
        (
            "name uppercase",
            rendered_with(|t| t.replace("\"fs-kernel-scene-stage\"", "\"Fs-X\"")),
        ),
        (
            "version a path",
            rendered_with(|t| t.replace("\"0.11.0\"", "\"1.0.0/../x\"")),
        ),
        (
            "version a word",
            rendered_with(|t| t.replace("\"0.11.0\"", "\"main\"")),
        ),
        (
            "reason empty",
            rendered_with(|t| t.replace("\"old kernel line, not attested\"", "\"\"")),
        ),
        (
            "source header uppercase",
            rendered_with(|t| t.replacen(SOURCE, &SOURCE.to_uppercase(), 1)),
        ),
        (
            "freeze header uppercase",
            rendered_with(|t| t.replacen(FREEZE, &FREEZE.to_uppercase(), 1)),
        ),
    ] {
        assert!(
            parse_extra_file(&bad).is_err(),
            "{what} must be refused when read"
        );
    }
    assert!(parse_extra_file(&rendered_with(str::to_owned)).is_ok());
}
