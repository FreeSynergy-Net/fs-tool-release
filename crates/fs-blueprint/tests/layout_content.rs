//! B3 (report of 21 Nov.): `new` makes a real forms description when the author brought none, and `check` is red when the description cannot be read by the host.
use fs_blueprint::check_layout::unreadable;
use fs_blueprint::cli::run;
use std::path::{Path, PathBuf};

fn cli(words: &[&str]) -> (i32, String) {
    let words: Vec<String> = words.iter().map(|w| (*w).to_string()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(&words, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap() + &String::from_utf8(err).unwrap(),
    )
}

fn scratch(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("layout-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn probe_catalog(dir: &Path) -> PathBuf {
    let path = dir.join("catalog.toml");
    let text = fs_blueprint::catalog_file::BUILTIN.replacen(
        "capabilities = [",
        "capabilities = [\"probing\", ",
        1,
    );
    std::fs::write(&path, text).unwrap();
    path
}

/// The probe blueprint alone (no `forms/` folder next to it).
fn bare_probe(dir: &Path) -> PathBuf {
    let src = dir.join("src");
    std::fs::create_dir_all(&src).unwrap();
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/probe/scaffold.toml");
    std::fs::copy(from, src.join("scaffold.toml")).unwrap();
    src
}

#[test]
fn new_makes_a_minimal_valid_forms_description_when_the_author_brought_none() {
    let d = scratch("made");
    let src = bare_probe(&d);
    let (cat, out) = (probe_catalog(&d), d.join("out"));
    let (code, text) = cli(&[
        "new",
        src.join("scaffold.toml").to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
        "--catalog",
        cat.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{text}");
    let made = std::fs::read_to_string(out.join("forms/simple.toml")).unwrap();
    assert_eq!(unreadable(&made), None, "{made}");
    for needle in [
        "kind = \"frontend\"",
        "id = \"simple\"",
        "extends = \"net.freesynergy.Probe\"",
        "exec = \"fs-forms-run\"",
        "contract = \"probing@>=0.1, <0.2\"",
        "lang = \"de\"",
    ] {
        assert!(made.contains(needle), "{needle} missing in\n{made}");
    }
    // the repo that was made checks clean, also against the generator (the seed is there, nothing drifts)
    let (code, text) = cli(&[
        "check",
        "--repo",
        out.to_str().unwrap(),
        "--catalog",
        cat.to_str().unwrap(),
        "--drift",
    ]);
    assert_eq!(code, 0, "{text}");
}

#[test]
fn a_description_the_author_brought_stays_and_is_not_replaced() {
    let d = scratch("kept");
    let src = bare_probe(&d);
    std::fs::create_dir_all(src.join("forms")).unwrap();
    let own = "schema = 3\nkind = \"frontend\"\nid = \"own\"\nextends = \"x\"\nexec = \"fs-forms-run\"\ntitle = \"t\"\n";
    std::fs::write(src.join("forms/simple.toml"), own).unwrap();
    let (cat, out) = (probe_catalog(&d), d.join("out"));
    let (code, text) = cli(&[
        "new",
        src.join("scaffold.toml").to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
        "--catalog",
        cat.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(
        std::fs::read_to_string(out.join("forms/simple.toml")).unwrap(),
        own
    );
}

#[test]
fn a_description_the_host_cannot_read_is_red_and_nothing_is_written() {
    let d = scratch("red");
    let src = bare_probe(&d);
    std::fs::create_dir_all(src.join("forms")).unwrap();
    std::fs::write(src.join("forms/simple.toml"), "# only a comment\n").unwrap();
    let (cat, out) = (probe_catalog(&d), d.join("out"));
    let (code, text) = cli(&[
        "new",
        src.join("scaffold.toml").to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
        "--catalog",
        cat.to_str().unwrap(),
    ]);
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains("layout-unreadable{path=forms/simple.toml, cause=key-missing schema}"),
        "{text}"
    );
    assert!(!out.exists());
}

#[test]
fn the_content_rules_of_the_head() {
    let ok = "schema = 3\nkind = \"frontend\"\nid = \"a\"\nextends = \"b\"\nexec = \"c\"\ntitle = \"d\"\n";
    assert_eq!(unreadable(ok), None);
    let cases = [
        ("not = toml [", "toml"),
        ("# comment\n", "key-missing schema"),
        ("schema = 1\n", "schema-unsupported"),
        ("schema = 2\n", "schema-unsupported"),
        ("schema = 5\n", "schema-unsupported"),
        ("schema = 3\nkind = \"backend\"\n", "kind"),
        (
            "schema = 3\nkind = \"frontend\"\nid = \"a\"\n",
            "key-missing extends",
        ),
        (&format!("{ok}wat = 1\n"), "key-unknown wat"),
        (&ok.replace("id = \"a\"", "id = \"\""), "key-missing id"),
    ];
    for (text, cause) in cases {
        assert_eq!(unreadable(text).as_deref(), Some(cause), "{text}");
    }
}

#[test]
fn format_3_and_4_are_read_and_the_newer_keys_are_known() {
    let head = "kind = \"frontend\"\nid = \"a\"\nextends = \"b\"\ntitle = \"d\"\n";
    // format 3 carries the runner key, format 4 has none
    assert_eq!(
        unreadable(&format!("schema = 3\nexec = \"c\"\n{head}")),
        None
    );
    assert_eq!(unreadable(&format!("schema = 4\n{head}")), None);
    // `sample` is a key of the exchange form (read by fs-forms-testdata)
    assert_eq!(
        unreadable(&format!("schema = 4\n{head}[sample]\nx = \"y\"\n")),
        None
    );
}

#[test]
fn exec_is_required_in_format_3_and_refused_in_format_4_like_the_host_does() {
    let head = "kind = \"frontend\"\nid = \"a\"\nextends = \"b\"\ntitle = \"d\"\n";
    assert_eq!(
        unreadable(&format!("schema = 3\n{head}")).as_deref(),
        Some("key-missing exec")
    );
    assert_eq!(
        unreadable(&format!("schema = 3\nexec = \"\"\n{head}")).as_deref(),
        Some("key-missing exec")
    );
    assert_eq!(
        unreadable(&format!("schema = 4\nexec = \"c\"\n{head}")).as_deref(),
        Some("exec-not-in-schema-4")
    );
}

#[test]
fn a_table_of_a_list_without_elem_is_refused_like_the_host_does() {
    let head = "schema = 3\nkind = \"frontend\"\nid = \"a\"\nextends = \"b\"\nexec = \"c\"\ntitle = \"d\"\n";
    let bad = format!("{head}[[requires]]\ncontract = \"x@>=0.1, <0.2\"\n");
    assert_eq!(unreadable(&bad).as_deref(), Some("key-missing elem"));
    let good = format!("{head}[[requires]]\nelem = \"requires:1\"\ncontract = \"x@>=0.1, <0.2\"\n");
    assert_eq!(unreadable(&good), None);
}

#[test]
fn the_contract_of_a_requires_must_be_spelled_like_the_host_reads_it() {
    let head = "schema = 3\nkind = \"frontend\"\nid = \"a\"\nextends = \"b\"\nexec = \"c\"\ntitle = \"d\"\n";
    for bad in [
        "tasks >=0.1 <0.2",
        "tasks@>=0.1 <0.2",
        "tasks@>=0.1,<0.2",
        "tasks@^0.1",
        "@>=0.1, <0.2",
        "",
    ] {
        let text = format!("{head}[[requires]]\nelem = \"requires:1\"\ncontract = \"{bad}\"\n");
        assert_eq!(
            unreadable(&text),
            Some(format!("range-invalid {bad}")),
            "{bad}"
        );
    }
    let src = format!("{head}[[source]]\nelem = \"source:1\"\ncontract = \"tasks >=0.1 <0.2\"\n");
    assert!(unreadable(&src).unwrap().starts_with("range-invalid"));
    for good in ["tasks@>=0.1, <0.2", "planning@>=0.0.1, <0.1.0"] {
        let text = format!("{head}[[requires]]\nelem = \"requires:1\"\ncontract = \"{good}\"\n");
        assert_eq!(unreadable(&text), None, "{good}");
    }
}

#[test]
fn with_two_frontends_the_brought_description_stays_and_only_the_missing_one_is_seeded() {
    // review card S1: two `[[frontend]]`, the author brings the description of ONE of them
    let d = scratch("two");
    let src = bare_probe(&d);
    let bp = src.join("scaffold.toml");
    let text = std::fs::read_to_string(&bp).unwrap();
    let second =
        "\n[[frontend]]\nstandard = \"board\"\nlayout = \"forms/board.toml\"\ncovers = \"all\"\n";
    std::fs::write(&bp, format!("{text}{second}")).unwrap();
    std::fs::create_dir_all(src.join("forms")).unwrap();
    let own = "schema = 3\nkind = \"frontend\"\nid = \"own\"\nextends = \"x\"\nexec = \"fs-forms-run\"\ntitle = \"t\"\n";
    std::fs::write(src.join("forms/board.toml"), own).unwrap();
    let (cat, out) = (probe_catalog(&d), d.join("out"));
    let (code, text) = cli(&[
        "new",
        bp.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
        "--catalog",
        cat.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{text}");
    // the brought one is kept byte for byte, the missing one is seeded with its own standard as id
    assert_eq!(
        std::fs::read_to_string(out.join("forms/board.toml")).unwrap(),
        own
    );
    let seeded = std::fs::read_to_string(out.join("forms/simple.toml")).unwrap();
    assert!(seeded.contains("id = \"simple\""), "{seeded}");
    assert!(seeded.contains("kind = \"frontend\""), "{seeded}");
}

/// The head of a fill as the forms host reads it: its own keys, the newest format only, a template range.
#[test]
fn a_fill_is_judged_by_its_own_head() {
    let ok = "schema = 4\nkind = \"fill\"\nuses = \"manager@>=1.0, <2.0\"\nid = \"people-manager\"\nextends = \"net.freesynergy.People\"\n\
              [param]\ntitle = \"t\"\n[sample]\nanchor = { month = \"2026-11\" }\n[[message]]\nkey = \"t\"\nlang = \"en\"\ntext = \"People\"\n";
    assert_eq!(unreadable(ok), None);
    for (from, to, cause) in [
        ("schema = 4", "schema = 3", "schema-unsupported"),
        ("kind = \"fill\"", "kind = \"template\"", "kind"),
        ("uses = \"manager@>=1.0, <2.0\"\n", "", "key-missing uses"),
        ("manager@>=1.0, <2.0", "manager", "range-invalid manager"),
        ("id = \"people-manager\"\n", "", "key-missing id"),
        ("[param]\n", "exec = \"x\"\n[param]\n", "key-unknown exec"),
        ("title = \"t\"", "title = 1", "type param"),
        ("[[message]]", "[message]", "type message"),
    ] {
        let text = ok.replacen(from, to, 1);
        assert_ne!(text, ok, "{from}");
        assert_eq!(unreadable(&text).as_deref(), Some(cause), "{text}");
    }
}
