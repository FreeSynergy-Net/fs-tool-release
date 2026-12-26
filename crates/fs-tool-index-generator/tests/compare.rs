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

// ---- expected additions: a generated-only row is accepted only when listed, with the same checksum ----

use fs_tool_index_generator::{compare_expecting, Expected};

fn with_extra() -> (BTreeMap<String, String>, BTreeMap<String, String>, Expected) {
    let (files, rows) = world(&[("fs-lib-a", "0.1.0", ""), ("fs-lib-b", "0.2.0", "")]);
    let generated = generate_imports(&rows, &files, &Lists::default(), &BTreeMap::new()).files;
    let (only_a, rows_a) = world(&[("fs-lib-a", "0.1.0", "")]);
    let reference = generate_imports(&rows_a, &only_a, &Lists::default(), &BTreeMap::new()).files;
    let b = rows.iter().find(|r| r.name == "fs-lib-b").unwrap();
    let expected = Expected {
        name: b.name.clone(),
        version: b.version.clone(),
        sha256: b.sha256.clone(),
    };
    (generated, reference, expected)
}

/// C-10: without a list, a generated-only row is a difference; with its list entry it is accepted and counted apart.
#[test]
fn c10_a_generated_only_row_is_accepted_only_when_listed() {
    let (generated, reference, expected) = with_extra();
    let plain = compare(&generated, &reference);
    assert!(!plain.rows_equal());
    assert_eq!(plain.differing_rows.len(), 1);
    let listed = compare_expecting(&generated, &reference, &[expected]);
    assert!(listed.rows_equal(), "{listed:?}");
    assert_eq!(
        (listed.rows, listed.reference_rows, listed.expected_rows),
        (2, 1, 1)
    );
}

/// C-11: a name alone never accepts a row: another checksum is red.
#[test]
fn c11_a_listed_row_with_another_checksum_is_red() {
    let (generated, reference, mut expected) = with_extra();
    expected.sha256 = "f".repeat(64);
    let result = compare_expecting(&generated, &reference, &[expected]);
    assert!(!result.rows_equal());
    assert!(result
        .differing_rows
        .iter()
        .any(|(_, why)| why.contains("another checksum")));
    assert_eq!(result.expected_rows, 0);
}

/// C-12: an entry that was not generated is red (the list is not a wish list).
#[test]
fn c12_a_listed_entry_that_was_not_generated_is_red() {
    let (generated, reference, expected) = with_extra();
    let ghost = Expected {
        name: "fs-lib-ghost".into(),
        version: "9.9.9".into(),
        sha256: expected.sha256.clone(),
    };
    let result = compare_expecting(&generated, &reference, &[expected, ghost]);
    assert!(!result.rows_equal());
    assert!(result
        .differing_rows
        .iter()
        .any(|(n, why)| n == "fs-lib-ghost" && why.contains("not generated")));
}

/// C-13: an entry that the reference already holds is stale and red, also when the rows are equal.
#[test]
fn c13_a_listed_entry_that_the_reference_already_holds_is_red() {
    let (generated, _, expected) = with_extra();
    let result = compare_expecting(&generated, &generated.clone(), &[expected]);
    assert!(!result.rows_equal());
    assert!(result
        .differing_rows
        .iter()
        .any(|(_, why)| why.contains("stale")));
}

/// C-14: an entry listed twice is red, and a second unlisted generated-only row stays red next to an accepted one.
#[test]
fn c14_an_entry_twice_and_an_unlisted_extra_row_are_red() {
    let (generated, reference, expected) = with_extra();
    let twice = compare_expecting(&generated, &reference, &[expected.clone(), expected]);
    assert!(!twice.rows_equal());
    assert!(twice
        .differing_rows
        .iter()
        .any(|(_, why)| why.contains("twice")));
    let (files, rows) = world(&[
        ("fs-lib-a", "0.1.0", ""),
        ("fs-lib-b", "0.2.0", ""),
        ("fs-lib-c", "0.3.0", ""),
    ]);
    let three = generate_imports(&rows, &files, &Lists::default(), &BTreeMap::new()).files;
    let b = rows.iter().find(|r| r.name == "fs-lib-b").unwrap();
    let only_b = Expected {
        name: b.name.clone(),
        version: b.version.clone(),
        sha256: b.sha256.clone(),
    };
    let result = compare_expecting(&three, &reference, &[only_b]);
    assert!(!result.rows_equal(), "fs-lib-c is not listed");
    assert_eq!(result.expected_rows, 1);
}

/// C-15: a list that accepts nothing and a folder without rows never prove equality.
#[test]
fn c15_an_empty_generated_folder_is_never_equal_even_with_a_list() {
    let (_, reference, expected) = with_extra();
    let result = compare_expecting(&BTreeMap::new(), &reference, &[expected]);
    assert!(!result.rows_equal());
}
