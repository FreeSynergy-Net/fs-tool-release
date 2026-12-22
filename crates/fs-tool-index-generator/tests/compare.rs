//! Pattern: Arrange-Act-Assert (compare: the whole canonical line, nothing dropped, config.json apart).

#![allow(dead_code)]

mod support;

use std::collections::BTreeMap;

use fs_tool_index_generator::{compare, generate_imports, path_of, Lists, Row};
use support::{folder_of, world};

#[test]
fn c1_equal_folders_compare_equal() {
    let (files, rows) = world(&[("fs-lib-a", "0.1.0", "")]);
    let generated = generate_imports(&rows, &files, &Lists::default(), &BTreeMap::new()).files;
    assert!(!generated.is_empty());
    let result = compare(&generated, &generated.clone());
    assert!(result.rows_equal());
    assert_eq!(result.rows, 1);
}

#[test]
fn c2_a_differing_checksum_is_named_by_row() {
    let (files, rows) = world(&[("fs-lib-a", "0.1.0", "")]);
    let generated = generate_imports(&rows, &files, &Lists::default(), &BTreeMap::new()).files;
    let mut reference = generated.clone();
    for line in reference.values_mut() {
        *line = line.replace(&rows[0].sha256, &"f".repeat(64));
    }
    let result = compare(&generated, &reference);
    assert_eq!(
        result.differing_rows,
        vec![("fs-lib-a".to_string(), "0.1.0".to_string())]
    );
}

#[test]
fn c3_config_json_is_reported_on_its_own_line_and_never_inside_all_rows_equal() {
    let (files, rows) = world(&[("fs-lib-a", "0.1.0", "")]);
    let mut generated = generate_imports(&rows, &files, &Lists::default(), &BTreeMap::new()).files;
    let mut reference = generated.clone();
    generated.insert(
        "config.json".into(),
        "{\"dl\":\"https://new/{crate}\"}".into(),
    );
    reference.insert(
        "config.json".into(),
        "{\"dl\":\"https://old/{crate}\"}".into(),
    );
    let result = compare(&generated, &reference);
    assert!(result.rows_equal(), "{:?}", result.differing_rows);
    assert!(result.config_note.is_some());
}

#[test]
fn c4_two_empty_folders_are_not_an_equality_proof() {
    let result = compare(&BTreeMap::new(), &BTreeMap::new());
    assert!(!result.rows_equal(), "0 rows compared proves nothing");
}

#[test]
fn c5_a_row_that_differs_only_in_its_dependencies_is_named() {
    let (a_files, a_rows) = world(&[("fs-lib-a", "0.1.0", "serde = \"1\"")]);
    let (b_files, b_rows) = world(&[("fs-lib-a", "0.1.0", "serde = \"1\"\nsemver = \"1\"")]);
    let generated = generate_imports(&a_rows, &a_files, &Lists::default(), &BTreeMap::new()).files;
    let mut reference =
        generate_imports(&b_rows, &b_files, &Lists::default(), &BTreeMap::new()).files;
    // the same checksum on both sides: only the dependency list differs
    for line in reference.values_mut() {
        *line = line.replace(&b_rows[0].sha256, &a_rows[0].sha256);
    }
    let result = compare(&generated, &reference);
    assert_eq!(
        result.differing_rows,
        vec![("fs-lib-a".to_string(), "0.1.0".to_string())]
    );
}

#[test]
fn c6_the_order_of_the_dependencies_in_a_line_does_not_count() {
    let (files, rows) = world(&[("fs-lib-a", "0.1.0", "serde = \"1\"\nsemver = \"1\"")]);
    let generated = generate_imports(&rows, &files, &Lists::default(), &BTreeMap::new()).files;
    let mut reference = generated.clone();
    for line in reference.values_mut() {
        let mut row = Row::from_line(line.trim()).expect("a row");
        row.deps.reverse();
        *line = format!("{}\n", row.line());
    }
    assert!(compare(&generated, &reference).rows_equal());
}

#[test]
fn m10a_a_garbage_line_is_a_named_differing_row_not_a_dropped_one() {
    let (files, rows) = world(&[("fs-lib-a", "0.1.0", "")]);
    let generated = generate_imports(&rows, &files, &Lists::default(), &BTreeMap::new()).files;
    let mut reference = generated.clone();
    for line in reference.values_mut() {
        line.push_str("this is not json\n");
    }
    let result = compare(&generated, &reference);
    assert!(!result.rows_equal());
    assert!(
        result
            .differing_rows
            .iter()
            .any(|(_, why)| why.contains("not JSON")),
        "{:?}",
        result.differing_rows
    );
}

#[test]
fn m10b_an_extra_key_in_a_line_is_a_difference() {
    let (files, rows) = world(&[("fs-lib-a", "0.1.0", "")]);
    let generated = generate_imports(&rows, &files, &Lists::default(), &BTreeMap::new()).files;
    let mut reference = generated.clone();
    for line in reference.values_mut() {
        *line = line.replacen('{', "{\"surprise\":true,", 1);
    }
    assert!(!compare(&generated, &reference).rows_equal());
}

#[test]
fn m10c_a_duplicate_version_in_a_file_is_named() {
    let (files, rows) = world(&[("fs-lib-a", "0.1.0", "")]);
    let generated = generate_imports(&rows, &files, &Lists::default(), &BTreeMap::new()).files;
    let mut reference = generated.clone();
    for line in reference.values_mut() {
        *line = format!("{line}{line}");
    }
    let result = compare(&generated, &reference);
    assert!(
        result
            .differing_rows
            .iter()
            .any(|(_, why)| why.contains("duplicate")),
        "{:?}",
        result.differing_rows
    );
}

#[test]
fn m10d_null_and_absent_keys_are_the_same_but_a_dependency_difference_is_not() {
    let (files, rows) = world(&[("fs-lib-a", "0.1.0", "serde = \"1\"")]);
    let generated = generate_imports(&rows, &files, &Lists::default(), &BTreeMap::new()).files;
    let stripped: String = generated
        .values()
        .next()
        .expect("a file")
        .replace(",\"links\":null", "");
    assert!(compare(&generated, &folder_of(&path_of("fs-lib-a"), &stripped)).rows_equal());
}

#[test]
fn k1_a_row_in_the_wrong_file_is_a_named_problem() {
    let (files, rows) = world(&[("fs-lib-a", "0.1.0", "")]);
    let generated = generate_imports(&rows, &files, &Lists::default(), &BTreeMap::new()).files;
    let text = generated.values().next().expect("a file").clone();
    let reference = folder_of("zz/zz/fs-lib-a", &text);
    let result = compare(&generated, &reference);
    assert!(!result.rows_equal());
    assert!(
        result
            .differing_rows
            .iter()
            .any(|(_, why)| why.contains("wrong file")),
        "{:?}",
        result.differing_rows
    );
}

#[test]
fn n4_a_problem_says_which_side_it_comes_from() {
    let (files, rows) = world(&[("fs-lib-a", "0.1.0", "")]);
    let generated = generate_imports(&rows, &files, &Lists::default(), &BTreeMap::new()).files;
    let mut reference = generated.clone();
    for line in reference.values_mut() {
        line.push_str("garbage\n");
    }
    let result = compare(&generated, &reference);
    assert!(
        result
            .differing_rows
            .iter()
            .any(|(_, why)| why.starts_with("reference line")),
        "{:?}",
        result.differing_rows
    );
}
