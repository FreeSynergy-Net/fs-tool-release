//! Pattern: none (test). Gate `english-names`: one red/green proof per kind of name, the baseline rules (new, stale, unsorted), the allow list, and the shipped data on this repo.

use std::fs;
use std::path::Path;

use fs_tool_ci::english_names::{
    check, tokens, CallTargets, CaseLabels, Data, FileNames, InputKeys, NameKind, RustIdents,
    StepIds, Subfields, WithKeys,
};

const GLOSSARY: &str =
    "pruefung\tcheck\nfreigabe\trelease\nkern\tcore\nmodul\tmodule\nlesen\tread\n";
const ALLOW: &str = "kern\tkernel is an English look-alike in this fixture\n";

fn data(baseline: &str) -> Data {
    Data::parse(GLOSSARY, ALLOW, baseline).unwrap()
}

fn put(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

fn names(kind: &dyn NameKind, root: &Path) -> Vec<String> {
    kind.names(root)
        .unwrap()
        .into_iter()
        .map(|n| n.text)
        .collect()
}

fn findings(root: &Path, baseline: &str) -> Vec<String> {
    check(root, &data(baseline))
        .unwrap()
        .findings
        .into_iter()
        .map(|f| f.0)
        .collect()
}

#[test]
fn tokens_split_on_separators_and_camel_case() {
    assert_eq!(tokens("modul-neu_lesen"), ["modul", "neu", "lesen"]);
    assert_eq!(tokens("checkPruefung2"), ["check", "pruefung2"]);
    assert_eq!(tokens("workflows/a.yaml"), ["workflows", "a", "yaml"]);
}

#[test]
fn file_names_red_for_german_green_for_english() {
    let d = tempfile::tempdir().unwrap();
    put(d.path(), "docs/pruefung.md", "x");
    put(d.path(), "docs/check.md", "x");
    assert_eq!(
        names(&FileNames, d.path()),
        ["docs/check.md", "docs/pruefung.md"]
    );
    let f = findings(d.path(), "");
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(f[0].contains("docs/pruefung.md"), "{f:?}");
}

#[test]
fn step_ids_red_for_german_green_for_english() {
    let d = tempfile::tempdir().unwrap();
    put(
        d.path(),
        "workflows/a.yaml",
        "do:\n  - freigabe:\n      call: x:1@fs\n  - release:\n      call: y:1@fs\n",
    );
    assert_eq!(names(&StepIds, d.path()), ["freigabe", "release"]);
    let f = findings(d.path(), "");
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(
        f[0].contains("(step) `freigabe`") && f[0].contains("workflows/a.yaml:2"),
        "{f:?}"
    );
}

#[test]
fn call_targets_red_for_german_green_for_english() {
    let d = tempfile::tempdir().unwrap();
    put(d.path(), "workflows/a.yaml", "do:\n  - one:\n      call: pruefung-lauf:0.0.1@fs\n  - two:\n      call: check-run:0.0.1@fs\n");
    assert_eq!(
        names(&CallTargets, d.path()),
        ["pruefung-lauf", "check-run"]
    );
    let f = findings(d.path(), "");
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(f[0].contains("(call) `pruefung-lauf`"), "{f:?}");
}

#[test]
fn input_keys_red_for_german_green_for_english() {
    let d = tempfile::tempdir().unwrap();
    put(d.path(), "workflows/a.yaml", "do:\n  - one:\n      with:\n        a: ${ .input.modul_name }\n        b: ${ .input.branch }\n");
    assert_eq!(names(&InputKeys, d.path()), ["modul_name", "branch"]);
    let f = findings(d.path(), "");
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(f[0].contains("(input) `modul_name`"), "{f:?}");
}

#[test]
fn case_labels_red_for_german_green_for_english() {
    let d = tempfile::tempdir().unwrap();
    put(d.path(), "workflows/a.yaml", "do:\n  - s:\n      switch:\n        - freigabe:\n            then: end\n        - proven:\n            then: continue\n      metadata:\n        pruefung: x\n");
    assert_eq!(names(&CaseLabels, d.path()), ["freigabe", "proven"]);
    let f = findings(d.path(), "");
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(
        f[0].contains("(case) `freigabe`") && f[0].contains("a.yaml:4"),
        "{f:?}"
    );
}

#[test]
fn with_keys_red_for_german_green_for_english() {
    let d = tempfile::tempdir().unwrap();
    put(d.path(), "workflows/a.yaml", "do:\n  - one:\n      call: x:1@fs\n      with:\n        modul: ${ .input.a }\n        repo: ${ .input.b }\n      export:\n        pruefung: 1\n");
    assert_eq!(names(&WithKeys, d.path()), ["modul", "repo"]);
    let f = findings(d.path(), "");
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(f[0].contains("(with) `modul`"), "{f:?}");
}

#[test]
fn subfields_red_for_german_green_for_english() {
    let d = tempfile::tempdir().unwrap();
    put(d.path(), "workflows/a.yaml", "do:\n  - one:\n      set:\n        lesen: 1\n        status: 2\n      with:\n        a: ${ .input.repo.freigabe }\n        b: ${ { head: $context.x.pruefung, \"kern\": 1, ok: 2 } }\n");
    assert_eq!(
        names(&Subfields, d.path()),
        ["lesen", "status", "freigabe", "x", "pruefung", "head", "ok"]
    );
    let f = findings(d.path(), "");
    assert_eq!(f.len(), 3, "{f:?}");
    assert!(f.iter().any(|m| m.contains("(subfield) `lesen`")), "{f:?}");
    assert!(
        f.iter().any(|m| m.contains("(subfield) `freigabe`")),
        "{f:?}"
    );
}

#[test]
fn rust_items_red_for_german_green_for_english() {
    let d = tempfile::tempdir().unwrap();
    put(d.path(), "crates/x/src/lib.rs", "// fn lesen_in_comment() {}\npub fn read_all() {}\n#[test]\nfn pruefung_is_red() {}\nstruct FreigabeGate;\n");
    assert_eq!(
        names(&RustIdents, d.path()),
        ["read_all", "pruefung_is_red", "FreigabeGate"]
    );
    let f = findings(d.path(), "");
    assert_eq!(f.len(), 2, "{f:?}");
}

#[test]
fn allow_list_takes_an_english_look_alike_out() {
    let d = tempfile::tempdir().unwrap();
    put(d.path(), "kern.txt", "x");
    assert_eq!(findings(d.path(), ""), Vec::<String>::new());
}

#[test]
fn allow_entry_without_stem_or_reason_is_an_error() {
    assert!(Data::parse(GLOSSARY, "unknown\treason\n", "").is_err());
    assert!(Data::parse(GLOSSARY, "kern\n", "").is_err());
}

#[test]
fn baseline_holds_the_old_stock_and_flags_new_and_stale() {
    let d = tempfile::tempdir().unwrap();
    put(d.path(), "pruefung.md", "x");
    // green: the German name is on the list
    assert_eq!(
        findings(d.path(), "file\tpruefung.md\n"),
        Vec::<String>::new()
    );
    // red: a second German name that is not on the list
    put(d.path(), "freigabe.md", "x");
    let f = findings(d.path(), "file\tpruefung.md\n");
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(f[0].starts_with("new German name"), "{f:?}");
    // red: a listed name that is gone (renamed) must leave the list
    fs::remove_file(d.path().join("freigabe.md")).unwrap();
    let f = findings(d.path(), "file\tfreigabe.md\nfile\tpruefung.md\n");
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(f[0].contains("remove it from the baseline"), "{f:?}");
    // red: not sorted
    put(d.path(), "freigabe.md", "x");
    let f = findings(d.path(), "file\tpruefung.md\nfile\tfreigabe.md\n");
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(f[0].contains("not sorted"), "{f:?}");
}

#[test]
fn declared_kinds_are_read_from_the_baseline_header() {
    let text = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/english-names-baseline.tsv"),
    )
    .unwrap();
    let declared = fs_tool_ci::english_names::declared_kinds(&text);
    assert!(declared.iter().any(|k| k == "subfield") && declared.iter().any(|k| k == "file"));
}

#[test]
fn the_shipped_data_is_green_on_this_repository() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let data = Data::load(&root.join("data")).unwrap();
    let report = check(&root, &data).unwrap();
    let f: Vec<&str> = report.findings.iter().map(|f| f.0.as_str()).collect();
    assert_eq!(
        f,
        Vec::<&str>::new(),
        "fix the name (English) or, only for a removed name, regenerate the baseline"
    );
}

#[test]
fn ratchet_prints_every_name_a_new_kind_admits_and_refuses_growth() {
    let old = "# kinds: file rust\nfile\ta\nrust\tb\n";
    let now = "# kinds: file rust with\nfile\ta\nrust\tb\nwith\tx\nwith\ty\n";
    let v = fs_tool_ci::english_names::compare_lists(old, now).unwrap();
    assert!(v.red.is_empty(), "{:?}", v.red);
    assert_eq!(
        v.info.len(),
        2,
        "every admitted name is printed: {:?}",
        v.info
    );
    assert!(v.info[0].contains("(with) admits `x`") && v.info[1].contains("(with) admits `y`"));
    let grown = "# kinds: file rust\nfile\ta\nfile\tc\nrust\tb\n";
    let v = fs_tool_ci::english_names::compare_lists(old, grown).unwrap();
    assert_eq!(v.red.len(), 1, "{:?}", v.red);
}

#[test]
fn ratchet_refuses_to_drop_a_kind_from_the_baseline_header() {
    let old = "# kinds: file rust\nfile\ta\n";
    let v = fs_tool_ci::english_names::compare_lists(old, "# kinds: file\nfile\ta\n").unwrap();
    assert_eq!(v.red.len(), 1, "{:?}", v.red);
    assert!(v.red[0].contains("dropped the kind `rust`"), "{:?}", v.red);
}

#[test]
fn a_workflow_that_cannot_be_read_is_an_error_not_skipped() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("workflows/bad.yaml");
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(&p, [0xff_u8, 0xfe, 0x00]).unwrap();
    let s = d.path().join("scripts/bin-tool");
    fs::create_dir_all(s.parent().unwrap()).unwrap();
    fs::write(&s, [0xff_u8, 0xfe, 0x00]).unwrap();
    let e = fs_tool_ci::english_names::ScriptLiterals
        .names(d.path())
        .unwrap_err();
    assert!(e.contains("scripts/bin-tool"), "{e}");
    for kind in [&WithKeys as &dyn NameKind, &StepIds] {
        let e = kind.names(d.path()).unwrap_err();
        assert!(e.contains("workflows/bad.yaml"), "{e}");
    }
}

#[test]
fn script_literals_find_german_dict_keys_and_values_but_not_comments_or_old_flag_aliases() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("scripts/tool.py");
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(
        &p,
        "# \"glieder\" in a comment\nx = {\"befunde\": 1, 'state': \"gruen\"}\np.add_argument(\"--links\", \"--glieder\")\n",
    )
    .unwrap();
    let names: Vec<String> = fs_tool_ci::english_names::ScriptLiterals
        .names(d.path())
        .unwrap()
        .into_iter()
        .map(|n| n.text)
        .collect();
    assert_eq!(names, ["befunde", "gruen", "state", "--links"], "{names:?}");
}

#[test]
fn a_toml_flow_gives_the_same_kinds_of_name_as_a_yaml_flow() {
    let d = tempfile::tempdir().unwrap();
    put(
        d.path(),
        "workflows/a.toml",
        "form = \"structural\"\n\n[[do]]\n[do.freigabe]\ncall = \"pruefung:0.0.1@fs\"\n\n[do.freigabe.with]\nkern = \"${ .input.modul }\"\n\n\
[[do]]\n[do.verteiler]\n\n[[do.verteiler.switch]]\n[do.verteiler.switch.lesen]\nthen = \"end\"\n\n[do.verteiler.set]\nzaehler = 1\n",
    );
    assert_eq!(names(&StepIds, d.path()), ["freigabe", "verteiler"]);
    assert_eq!(names(&CallTargets, d.path()), ["pruefung"]);
    assert_eq!(names(&CaseLabels, d.path()), ["lesen"]);
    assert_eq!(names(&WithKeys, d.path()), ["kern"]);
    assert!(names(&Subfields, d.path()).contains(&"zaehler".to_string()));
    assert_eq!(names(&InputKeys, d.path()), ["modul"]);
}
