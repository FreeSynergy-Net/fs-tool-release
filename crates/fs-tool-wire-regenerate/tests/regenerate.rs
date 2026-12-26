//! The config and the tool, on a one-schema fixture. Pattern: none (tests).

use std::path::{Path, PathBuf};

use fs_tool_wire_regenerate::config::{Config, Source};
use fs_tool_wire_regenerate::{check, read_config, run};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixture")
}

fn scratch(tag: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{tag}-{}", std::process::id()))
}

const GOOD: &str = r#"
schema_dir = "schema"
output_dir = "src"
schemas = ["a", "b_2"]
[[import]]
name = "annotations"
file_id = "0x916f_ad50_f1c1_4440"
crate = "fs_core_contract"
[[import]]
dir = "../other/schema"
file_id = "0x1"
crate = "other"
"#;

#[test]
fn a_good_config_is_read_whole() {
    let c = Config::parse(GOOD).unwrap();
    assert_eq!(c.schemas, ["a", "b_2"]);
    assert_eq!(c.imports.len(), 2);
    assert_eq!(c.imports[0].source, Source::Annotations);
    assert_eq!(c.imports[1].source, Source::Dir("../other/schema".into()));
    let map = c.provide_map();
    assert_eq!(map[&0x916f_ad50_f1c1_4440], "fs_core_contract");
    assert_eq!(map[&1], "other");
}

#[test]
fn a_bad_config_is_refused_with_its_reason() {
    let bad = [
        (
            "schema_dir = \"s\"\noutput_dir = \"o\"\nschemas = []\n",
            "empty",
        ),
        (
            "schema_dir = \"s\"\noutput_dir = \"o\"\nschemas = [\"a\", \"a\"]\n",
            "twice",
        ),
        (
            "schema_dir = \"s\"\noutput_dir = \"o\"\nschemas = [\"A\"]\n",
            "plain name",
        ),
        (
            "schema_dir = \"s\"\noutput_dir = \"o\"\nschemas = [\"../a\"]\n",
            "plain name",
        ),
        ("schema_dir = \"s\"\nschemas = [\"a\"]\n", "output_dir"),
        (
            "schema_dir = \"s\"\noutput_dir = \"o\"\nschemas = [\"a\"]\nextra = 1\n",
            "unknown key",
        ),
        (
            "schema_dir = \"s\"\noutput_dir = \"o\"\nschemas = [\"a\"]\n[[import]]\nname = \"nope\"\nfile_id = \"0x1\"\ncrate = \"c\"\n",
            "not known",
        ),
        (
            "schema_dir = \"s\"\noutput_dir = \"o\"\nschemas = [\"a\"]\n[[import]]\nname = \"annotations\"\ndir = \"d\"\nfile_id = \"0x1\"\ncrate = \"c\"\n",
            "exactly one",
        ),
        (
            "schema_dir = \"s\"\noutput_dir = \"o\"\nschemas = [\"a\"]\n[[import]]\nname = \"annotations\"\nfile_id = \"12\"\ncrate = \"c\"\n",
            "starts with 0x",
        ),
        (
            "schema_dir = \"s\"\noutput_dir = \"o\"\nschemas = [\"a\"]\n[[import]]\nname = \"annotations\"\nfile_id = \"0xzz\"\ncrate = \"c\"\n",
            "no number",
        ),
        (
            "schema_dir = \"s\"\noutput_dir = \"o\"\nschemas = [\"a\"]\n[[import]]\nname = \"annotations\"\nfile_id = \"0x1\"\ncrate = \"C-x\"\n",
            "crate name",
        ),
        (
            "schema_dir = \"s\"\noutput_dir = \"o\"\nschemas = [\"a\"]\n[[import]]\nname = \"types\"\nfile_id = \"0x1\"\ncrate = \"c\"\n",
            "not known",
        ),
        ("not toml [", "capnp-gen.toml"),
    ];
    for (text, reason) in bad {
        let e = Config::parse(text).unwrap_err();
        assert!(e.contains(reason), "{reason}: {e}");
    }
}

#[test]
fn the_tool_writes_one_file_per_schema_and_check_agrees_with_the_committed_one() {
    let base = fixture();
    let config = read_config(&base.join("capnp-gen.toml")).unwrap();
    let work = scratch("write");
    let written = run(&config, &base, Some(&work)).unwrap();
    assert_eq!(written.files, ["demo_capnp.rs"]);
    let text = std::fs::read_to_string(work.join("demo_capnp.rs")).unwrap();
    assert!(text.contains("pub mod hello"), "{text}");
    let problems = check(&config, &base, &scratch("check")).unwrap();
    assert_eq!(problems, Vec::<String>::new());
    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn check_names_a_changed_a_missing_and_a_stray_file() {
    let base = scratch("copy");
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("schema")).unwrap();
    std::fs::create_dir_all(base.join("src")).unwrap();
    for f in ["capnp-gen.toml", "schema/demo.capnp", "src/demo_capnp.rs"] {
        std::fs::copy(fixture().join(f), base.join(f)).unwrap();
    }
    let config = read_config(&base.join("capnp-gen.toml")).unwrap();
    assert_eq!(
        check(&config, &base, &scratch("c1")).unwrap(),
        Vec::<String>::new()
    );
    std::fs::write(base.join("src/demo_capnp.rs"), "// edited\n").unwrap();
    assert_eq!(
        check(&config, &base, &scratch("c2")).unwrap(),
        ["demo_capnp.rs differs from the committed file"]
    );
    std::fs::remove_file(base.join("src/demo_capnp.rs")).unwrap();
    assert_eq!(
        check(&config, &base, &scratch("c3")).unwrap(),
        ["demo_capnp.rs is not committed"]
    );
    std::fs::write(base.join("src/old_capnp.rs"), "").unwrap();
    assert!(
        check(&config, &base, &scratch("c4"))
            .unwrap()
            .contains(&"old_capnp.rs is committed but no schema generates it".to_owned())
    );
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_missing_schema_file_is_named() {
    let base = scratch("missing");
    std::fs::create_dir_all(base.join("schema")).unwrap();
    let config =
        Config::parse("schema_dir = \"schema\"\noutput_dir = \"src\"\nschemas = [\"gone\"]\n")
            .unwrap();
    let e = run(&config, &base, None).unwrap_err();
    assert!(e.contains("gone.capnp"), "{e}");
    let _ = std::fs::remove_dir_all(&base);
}
