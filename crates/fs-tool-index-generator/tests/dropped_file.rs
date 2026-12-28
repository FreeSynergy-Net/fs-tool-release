//! Pattern: Arrange-Act-Assert (the dropped file: strict, sorted, the same set gives the same bytes).

use fs_tool_index_generator::{parse_dropped_file, render_dropped_file, DroppedRow};

const SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn row(name: &str, version: &str) -> DroppedRow {
    DroppedRow {
        name: name.into(),
        version: version.into(),
        sha256: SHA.into(),
    }
}

#[test]
fn d1_the_file_is_sorted_without_doubles_and_reads_back_equal() {
    let text = render_dropped_file(&[
        row("b", "1.0.0"),
        row("a", "1.1.0"),
        row("a", "1.0.0"),
        row("a", "1.0.0"),
    ]);
    assert_eq!(
        text,
        format!("a\t1.0.0\t{SHA}\na\t1.1.0\t{SHA}\nb\t1.0.0\t{SHA}\n")
    );
    assert_eq!(
        parse_dropped_file(&text).expect("reads"),
        [row("a", "1.0.0"), row("a", "1.1.0"), row("b", "1.0.0")]
    );
    assert_eq!(render_dropped_file(&[]), "");
    assert_eq!(
        parse_dropped_file("").expect("empty"),
        Vec::<DroppedRow>::new()
    );
}

#[test]
fn d2_a_bad_line_an_upper_case_sum_a_wrong_order_and_a_double_are_errors() {
    for bad in [
        "a\t1.0.0\n".to_string(),
        format!("a\t1.0.0\t{SHA}\textra\n"),
        format!("a\t1.0.0\t{}\n", SHA.to_uppercase()),
        format!("a\t1.0.0\t{}\n", &SHA[1..]),
        format!("\t1.0.0\t{SHA}\n"),
        format!("b\t1.0.0\t{SHA}\na\t1.0.0\t{SHA}\n"),
        format!("a\t1.0.0\t{SHA}\na\t1.0.0\t{SHA}\n"),
    ] {
        assert!(parse_dropped_file(&bad).is_err(), "{bad:?}");
    }
}
