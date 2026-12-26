//! Pattern: none (test). The rules of `samples.check` that the sound sheet cannot show (a choice, a secret, an owned field, a reference to
//! a person), on a small sheet made by hand, and the command over a module folder (also `sheet/samples.toml`).

mod support;

use std::path::Path;

use fs_tool_samples::cli::run;
use fs_tool_samples::cli_check::CHECK_WORD;
use fs_tool_samples::{audit, Sheet, SheetField, SheetKind};
use support::fixture;

fn notes() -> Sheet {
    let mut owner = SheetField::new("owner", "reference");
    owner.target = Some("Person".into());
    let mut state = SheetField::new("state", "choice");
    state.choices = vec!["open".into(), "done".into()];
    let mut title = SheetField::new("title", "line");
    title.required = true;
    Sheet {
        module: "notes".into(),
        contract: "notes".into(),
        kinds: vec![SheetKind {
            key: "notes".into(),
            object: Some("Note".into()),
            fields: vec![
                title,
                owner,
                state,
                SheetField::new("pin", "secret"),
                SheetField::new("steps", "reference"),
            ],
            owned: vec!["steps".into()],
        }],
    }
}

fn lines(extra: &str) -> Vec<String> {
    let file = format!("people = [\"ann\"]\n[[notes]]\nid = \"n\"\ntitle = {{ en = \"Note\", de = \"Notiz\" }}\n{extra}\n");
    audit(&file, &notes(), Path::new("samples"))
        .iter()
        .map(ToString::to_string)
        .collect()
}

#[test]
fn a_language_table_on_a_line_field_and_a_sample_person_are_taken() {
    assert_eq!(
        lines("owner = \"ann\"\nstate = \"open\"\nsteps = [{ title = \"one\" }]"),
        Vec::<String>::new()
    );
}

#[test]
fn a_word_that_is_no_choice_is_refused() {
    assert!(lines("state = \"later\"")
        .iter()
        .any(|l| l.ends_with("fix: use one of: open, done")));
}

#[test]
fn a_secret_is_refused() {
    assert!(lines("pin = \"1234\"")
        .iter()
        .any(|l| l.contains("is secret")));
}

#[test]
fn an_owned_field_given_as_a_value_is_refused() {
    assert!(lines("steps = \"one\"")
        .iter()
        .any(|l| l.contains("is an owned field")));
}

#[test]
fn a_person_who_is_no_sample_person_is_refused() {
    assert!(lines("owner = \"bob\"")
        .iter()
        .any(|l| l.contains("add `bob` to `people = [..]`")));
}

fn call(words: &[&str]) -> (Result<i32, String>, String) {
    let words: Vec<String> = words.iter().map(|w| (*w).to_owned()).collect();
    let mut out = Vec::new();
    let code = run(&words, &mut out);
    (code, String::from_utf8(out).expect("utf-8"))
}

fn module(name: &str, place: &str, text: &str) -> std::path::PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("samples-check-cli")
        .join(name);
    drop(std::fs::remove_dir_all(&dir));
    std::fs::create_dir_all(dir.join("catalog")).expect("folder");
    std::fs::copy(
        fixture("sound/catalog/commands.json"),
        dir.join("catalog/commands.json"),
    )
    .expect("sheet");
    let target = dir.join(place);
    std::fs::create_dir_all(target.parent().expect("parent")).expect("folder");
    std::fs::write(target, text).expect("samples");
    dir
}

#[test]
fn the_command_takes_the_golden_file_and_names_the_path_it_read() {
    let dir = module("ok", "samples.toml", &support::text("sound/samples.toml"));
    let (code, out) = call(&[CHECK_WORD, dir.to_str().expect("path")]);
    assert_eq!(code, Ok(0), "{out}");
    assert!(
        out.contains("read ") && out.contains("samples.toml") && out.contains("GREEN"),
        "{out}"
    );
}

#[test]
fn the_command_reads_sheet_samples_and_names_every_fault_with_the_file() {
    let dir = module("sheet", "sheet/samples.toml", "[[sound]]\nname = \"A\"\n");
    let (code, out) = call(&[CHECK_WORD, dir.to_str().expect("path")]);
    assert_eq!(code, Ok(1), "{out}");
    assert!(
        out.contains("sheet/samples.toml: table `sound`, table `sound` is not a kind key"),
        "{out}"
    );
    assert!(out.contains("RED samples.check: 4 faults"), "{out}");
}

#[test]
fn wrong_words_are_refused() {
    assert!(call(&[CHECK_WORD]).0.is_err());
    assert!(call(&[CHECK_WORD, ".", "--colour"]).0.is_err());
    assert!(call(&[CHECK_WORD, "/no/such/folder"]).0.is_err());
}
