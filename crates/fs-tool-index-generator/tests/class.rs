//! Pattern: Arrange-Act-Assert (the class file of the producer: every row has exactly one class with its provenance, never inferred; the import triples).

use fs_tool_index_generator::{
    class_file, combine, import_triples, prune, Class, ImportReport, Locked, Report, Row,
};

const SIGNER: &str = "5555555555555555555555555555555555555555";
const IMPORT: &str = "7777777777777777777777777777777777777777";

fn attested(name: &str, vers: &str, cksum: &str) -> Report {
    let mut r = Report::default();
    r.rows
        .entry(name.to_string())
        .or_default()
        .push(Row::new(name, vers, cksum));
    r.classes.insert(
        (name.to_string(), vers.to_string()),
        Class::Attested {
            repository: "FreeSynergy-Net/fs-lib-a".into(),
            tag: format!("v{vers}"),
            signer_commit: SIGNER.into(),
        },
    );
    r
}

fn imported(name: &str, vers: &str, cksum: &str) -> ImportReport {
    let mut r = ImportReport::default();
    r.rows
        .entry(name.to_string())
        .or_default()
        .push(Row::new(name, vers, cksum));
    r
}

#[test]
fn c1_an_attested_row_names_repository_tag_and_signer_commit() {
    let text = class_file(&attested("fs-lib-a", "0.2.0", "aa"), IMPORT).expect("ok");
    assert_eq!(
        text,
        format!("fs-lib-a\t0.2.0\tattested\taa\thttps://github.com/FreeSynergy-Net/fs-lib-a#v0.2.0#{SIGNER}\n")
    );
}

#[test]
fn c2_an_imported_row_names_the_import_commit_and_the_lines_are_sorted() {
    let both = combine(
        attested("fs-lib-a", "0.2.0", "aa"),
        imported("fs-lib-a", "0.1.0", "bb"),
    );
    let text = class_file(&both, IMPORT).expect("ok");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(
        lines[0],
        format!("fs-lib-a\t0.1.0\timported\tbb\timport:{IMPORT}")
    );
    assert!(lines[1].starts_with("fs-lib-a\t0.2.0\tattested\taa\t"));
    assert_eq!(
        text,
        class_file(&both, IMPORT).expect("again"),
        "same twice"
    );
}

#[test]
fn c3_a_version_in_both_sources_is_imported_never_attested() {
    let both = combine(
        attested("fs-lib-a", "0.1.0", "aa"),
        imported("fs-lib-a", "0.1.0", "bb"),
    );
    assert_eq!(
        both.classes[&("fs-lib-a".into(), "0.1.0".into())],
        Class::Imported
    );
    assert!(both.red.contains_key("fs-lib-a 0.1.0"));
}

#[test]
fn c4_a_row_without_a_class_and_a_class_without_a_row_are_errors() {
    let mut r = attested("fs-lib-a", "0.2.0", "aa");
    r.rows
        .get_mut("fs-lib-a")
        .unwrap()
        .push(Row::new("fs-lib-a", "0.3.0", "cc"));
    assert!(class_file(&r, IMPORT).unwrap_err().contains("no class"));
    let mut r = attested("fs-lib-a", "0.2.0", "aa");
    r.classes
        .insert(("ghost".into(), "1.0.0".into()), Class::Imported);
    assert!(class_file(&r, IMPORT).unwrap_err().contains("no row"));
}

#[test]
fn c5_a_signer_or_import_commit_that_is_not_40_lower_case_hex_is_an_error() {
    let mut r = attested("fs-lib-a", "0.2.0", "aa");
    r.classes.insert(
        ("fs-lib-a".into(), "0.2.0".into()),
        Class::Attested {
            repository: "FreeSynergy-Net/fs-lib-a".into(),
            tag: "v0.2.0".into(),
            signer_commit: "ABC".into(),
        },
    );
    assert!(class_file(&r, IMPORT).is_err());
    let both = combine(Report::default(), imported("fs-lib-a", "0.1.0", "bb"));
    assert!(class_file(&both, "unknown").is_err());
    assert!(class_file(&both, "ABCDEF0123456789ABCDEF0123456789ABCDEF01").is_err());
    assert!(class_file(&both, "abcdef0123456789abcdef0123456789abcdef01").is_ok());
}

#[test]
fn c6_a_tab_or_line_break_in_a_tag_is_an_error() {
    let mut r = attested("fs-lib-a", "0.2.0", "aa");
    r.classes.insert(
        ("fs-lib-a".into(), "0.2.0".into()),
        Class::Attested {
            repository: "FreeSynergy-Net/fs-lib-a".into(),
            tag: "v0.2.0\tx".into(),
            signer_commit: SIGNER.into(),
        },
    );
    assert!(class_file(&r, IMPORT).is_err());
}

#[test]
fn c7_the_import_triples_hold_only_imported_rows_with_the_checksum_of_the_row() {
    let both = combine(
        attested("fs-lib-a", "0.2.0", "aa"),
        imported("fs-lib-a", "0.1.0", "bb"),
    );
    assert_eq!(
        import_triples(&both).expect("ok"),
        "[[crate]]\nname = \"fs-lib-a\"\nversion = \"0.1.0\"\nsha256 = \"bb\"\n\n"
    );
    assert_eq!(
        import_triples(&attested("x", "1.0.0", "aa")).expect("ok"),
        ""
    );
}

#[test]
fn c8_prune_keeps_the_class_of_every_kept_row_and_of_no_dropped_row() {
    let mut both = combine(Report::default(), imported("fs-lib-a", "1.0.0", "aa"));
    both.rows
        .get_mut("fs-lib-a")
        .unwrap()
        .push(Row::new("fs-lib-a", "1.1.0", "bb"));
    both.classes
        .insert(("fs-lib-a".into(), "1.1.0".into()), Class::Imported);
    let (out, dropped) = prune(both, &Locked::default());
    assert_eq!(dropped.len(), 1);
    assert_eq!(out.classes.len(), 1);
    assert_eq!(
        class_file(&out, IMPORT)
            .expect("one line per kept row")
            .lines()
            .count(),
        1
    );
}

#[test]
fn c9_a_hash_sign_in_the_repository_or_the_tag_is_an_error() {
    for (repository, tag) in [
        ("FreeSynergy-Net/a#b", "v0.2.0"),
        ("FreeSynergy-Net/a", "v0.2.0#x"),
    ] {
        let mut r = attested("fs-lib-a", "0.2.0", "aa");
        r.classes.insert(
            ("fs-lib-a".into(), "0.2.0".into()),
            Class::Attested {
                repository: repository.into(),
                tag: tag.into(),
                signer_commit: SIGNER.into(),
            },
        );
        assert!(
            class_file(&r, IMPORT).unwrap_err().contains('#'),
            "{repository} {tag}"
        );
    }
}
