//! Pattern: Arrange-Act-Assert (kit rows of the import path and of `compare`, R2 step 1; RED first: the generator body follows).
//! The `.crate` files are real tar.gz archives built in the test, so the row must come from the crate's own `Cargo.toml` and its recomputed sha256.

use std::collections::BTreeMap;
use std::io::Write;

use fs_tool_index_generator::{
    compare, generate_imports, path_of, CrateFiles, ImportRow, Lists, Row,
};
use sha2::{Digest, Sha256};

struct Folder(BTreeMap<(String, String), Vec<u8>>);
impl CrateFiles for Folder {
    fn bytes(&self, name: &str, version: &str) -> Option<Vec<u8>> {
        self.0
            .get(&(name.to_string(), version.to_string()))
            .cloned()
    }
}

fn crate_bytes(name: &str, version: &str, deps: &str) -> Vec<u8> {
    let manifest = format!("[package]\nname = \"{name}\"\nversion = \"{version}\"\nedition = \"2021\"\n\n[dependencies]\n{deps}\n");
    let mut tar = tar::Builder::new(Vec::new());
    let mut header = tar::Header::new_gnu();
    header.set_size(manifest.len() as u64);
    header.set_mode(0o644);
    header.set_mtime(0);
    header.set_cksum();
    tar.append_data(
        &mut header,
        format!("{name}-{version}/Cargo.toml"),
        manifest.as_bytes(),
    )
    .expect("append");
    let raw = tar.into_inner().expect("tar");
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    gz.write_all(&raw).expect("gz");
    gz.finish().expect("gz finish")
}

fn sha(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

fn world(entries: &[(&str, &str, &str)]) -> (Folder, Vec<ImportRow>) {
    let mut files = BTreeMap::new();
    let mut rows = Vec::new();
    for (name, version, deps) in entries {
        let bytes = crate_bytes(name, version, deps);
        rows.push(ImportRow {
            name: (*name).into(),
            version: (*version).into(),
            sha256: sha(&bytes),
        });
        files.insert(((*name).to_string(), (*version).to_string()), bytes);
    }
    (Folder(files), rows)
}

#[test]
fn i1_an_import_row_is_built_from_the_crate_itself_with_its_recomputed_checksum() {
    let (files, rows) = world(&[("fs-lib-a", "0.1.0", "serde = \"1\"")]);
    let report = generate_imports(&rows, &files, &Lists::default(), &BTreeMap::new());
    let line = report
        .files
        .get(&path_of("fs-lib-a"))
        .expect("a file for fs-lib-a");
    assert!(
        line.contains(&format!("\"cksum\":\"{}\"", rows[0].sha256)),
        "{line}"
    );
    assert!(
        line.contains("\"req\":\"^1\""),
        "the dependency comes from the crate's Cargo.toml: {line}"
    );
    assert!(report.refused.is_empty(), "{:?}", report.refused);
}

#[test]
fn i2_the_same_imports_twice_and_in_another_order_give_the_same_bytes() {
    let (files, rows) = world(&[("fs-lib-a", "0.1.0", ""), ("fs-lib-b", "0.2.0", "")]);
    let one = generate_imports(&rows, &files, &Lists::default(), &BTreeMap::new()).files;
    assert!(!one.is_empty());
    let mut shuffled = rows.clone();
    shuffled.reverse();
    assert_eq!(
        one,
        generate_imports(&shuffled, &files, &Lists::default(), &BTreeMap::new()).files
    );
}

#[test]
fn i3_a_listed_checksum_that_does_not_match_the_bytes_gets_no_row() {
    let (files, mut rows) = world(&[("fs-lib-a", "0.1.0", "")]);
    rows[0].sha256 = "0".repeat(64);
    let report = generate_imports(&rows, &files, &Lists::default(), &BTreeMap::new());
    assert!(report.files.is_empty(), "{:?}", report.files);
    assert!(
        report
            .refused
            .contains_key(&("fs-lib-a".into(), "0.1.0".into())),
        "{:?}",
        report.refused
    );
}

#[test]
fn i4_a_missing_crate_file_gets_no_row_and_is_named() {
    let rows = vec![ImportRow {
        name: "fs-lib-a".into(),
        version: "0.1.0".into(),
        sha256: "aa".into(),
    }];
    let report = generate_imports(
        &rows,
        &Folder(BTreeMap::new()),
        &Lists::default(),
        &BTreeMap::new(),
    );
    assert!(report.files.is_empty());
    assert!(report
        .refused
        .contains_key(&("fs-lib-a".into(), "0.1.0".into())));
}

#[test]
fn i5_a_row_that_exists_with_another_checksum_is_refused_never_rewritten() {
    let (files, rows) = world(&[("fs-lib-a", "0.1.0", "")]);
    let mut previous = BTreeMap::new();
    previous.insert(
        ("fs-lib-a".to_string(), "0.1.0".to_string()),
        Row::new("fs-lib-a", "0.1.0", "OTHER"),
    );
    let report = generate_imports(&rows, &files, &Lists::default(), &previous);
    assert!(
        report
            .refused
            .contains_key(&("fs-lib-a".into(), "0.1.0".into())),
        "{:?}",
        report.refused
    );
}

#[test]
fn i6_a_yank_line_writes_yanked_true_and_a_skip_line_writes_no_row() {
    let (files, rows) = world(&[("fs-lib-a", "0.1.0", ""), ("fs-lib-b", "0.2.0", "")]);
    let lists = Lists {
        yanks: vec![("fs-lib-a".into(), "0.1.0".into(), "bad release".into())],
        skips: vec![("fs-lib-b".into(), "0.2.0".into(), "never wanted".into())],
        ..Lists::default()
    };
    let report = generate_imports(&rows, &files, &lists, &BTreeMap::new());
    assert!(report.files[&path_of("fs-lib-a")].contains("\"yanked\":true"));
    assert!(
        !report.files.contains_key(&path_of("fs-lib-b")),
        "{:?}",
        report.files
    );
}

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
fn n1_a_name_that_is_not_ascii_is_refused_and_never_panics() {
    assert!(!fs_tool_index_generator::valid_name("fs-lib-ä"));
    assert_ne!(path_of("fs-lib-ä"), "");
    let (files, mut rows) = world(&[("fs-lib-a", "0.1.0", "")]);
    rows[0].name = "fs-lib-ä".into();
    let report = generate_imports(&rows, &files, &Lists::default(), &BTreeMap::new());
    assert!(report.files.is_empty());
    assert!(report
        .refused
        .contains_key(&("fs-lib-ä".to_string(), "0.1.0".to_string())));
}

fn folder_of(path: &str, text: &str) -> BTreeMap<String, String> {
    BTreeMap::from([(path.to_string(), text.to_string())])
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

fn crate_with_manifest_in(dir: &str, manifest: &str) -> Vec<u8> {
    let mut tar = tar::Builder::new(Vec::new());
    let mut header = tar::Header::new_gnu();
    header.set_size(manifest.len() as u64);
    header.set_mode(0o644);
    header.set_mtime(0);
    header.set_cksum();
    tar.append_data(
        &mut header,
        format!("{dir}/Cargo.toml"),
        manifest.as_bytes(),
    )
    .expect("append");
    let raw = tar.into_inner().expect("tar");
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    gz.write_all(&raw).expect("gz");
    gz.finish().expect("gz finish")
}

#[test]
fn m11_a_manifest_over_the_cap_is_refused_and_named() {
    let big = format!(
        "[package]\nname = \"fs-lib-a\"\nversion = \"0.1.0\"\n# {}\n",
        "x".repeat(2 * 1024 * 1024)
    );
    let bytes = crate_with_manifest_in("fs-lib-a-0.1.0", &big);
    let err = fs_tool_index_generator::row_from_crate(&bytes).expect_err("over the cap");
    assert!(err.contains("larger than"), "{err}");
}

#[test]
fn n2_a_manifest_outside_name_version_folder_is_refused() {
    let manifest = "[package]\nname = \"fs-lib-a\"\nversion = \"0.1.0\"\n";
    let bytes = crate_with_manifest_in("something-else", manifest);
    let err = fs_tool_index_generator::row_from_crate(&bytes).expect_err("wrong folder");
    assert!(err.contains("not in fs-lib-a-0.1.0"), "{err}");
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

#[test]
fn n5_the_same_version_twice_in_the_import_list_is_refused_the_second_time() {
    let (files, rows) = world(&[("fs-lib-a", "0.1.0", "")]);
    let twice = vec![rows[0].clone(), rows[0].clone()];
    let report = generate_imports(&twice, &files, &Lists::default(), &BTreeMap::new());
    let text = report.files.values().next().expect("one file");
    assert_eq!(text.lines().count(), 1, "{text}");
    assert!(report
        .refused
        .get(&("fs-lib-a".to_string(), "0.1.0".to_string()))
        .is_some_and(|w| w.contains("twice")));
}

fn only_row(files: &BTreeMap<String, String>) -> Row {
    Row::from_line(
        files
            .values()
            .next()
            .expect("a file")
            .lines()
            .next()
            .expect("a line"),
    )
    .expect("a row")
}

#[test]
fn r1_a_dependency_without_registry_index_is_crates_io_and_one_with_our_index_has_no_registry() {
    let deps = "serde = \"1\"\nfs-x = { version = \"0.1\", registry-index = \"https://github.com/FreeSynergy-Net/fs-crates\" }\nother = { version = \"2\", registry-index = \"https://example.invalid/index\" }";
    let (files, rows) = world(&[("fs-lib-a", "0.1.0", deps)]);
    let row = only_row(&generate_imports(&rows, &files, &Lists::default(), &BTreeMap::new()).files);
    let registry = |name: &str| {
        row.deps
            .iter()
            .find(|d| d.name == name)
            .expect("dep")
            .registry
            .clone()
    };
    assert_eq!(
        registry("serde").as_deref(),
        Some("https://github.com/rust-lang/crates.io-index")
    );
    assert_eq!(registry("fs-x"), None);
    assert_eq!(
        registry("other").as_deref(),
        Some("https://example.invalid/index")
    );
}

#[test]
fn r2_an_import_keeps_the_old_row_without_rust_version_and_the_feature_order_of_the_manifest() {
    let manifest = "serde = { version = \"1\", features = [\"rt\", \"macros\"] }";
    let (files, rows) = world(&[("fs-lib-a", "0.1.0", manifest)]);
    let row = only_row(&generate_imports(&rows, &files, &Lists::default(), &BTreeMap::new()).files);
    assert_eq!(row.rust_version, None);
    assert_eq!(
        row.deps[0].features,
        vec!["rt".to_string(), "macros".to_string()]
    );
    // the same set in another order is still an equal row
    let mut other = row.clone();
    other.deps[0].features.reverse();
    let a = BTreeMap::from([(path_of("fs-lib-a"), format!("{}\n", row.line()))]);
    let b = BTreeMap::from([(path_of("fs-lib-a"), format!("{}\n", other.line()))]);
    assert!(compare(&a, &b).rows_equal());
}
