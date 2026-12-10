//! Pattern: Specification test – the field lists of `commands.toml` (COMMAND, PARAM) must equal what the PINNED `fs-module` reader (`commands_json.rs`) reads, so a new `DeclaredCommand` field turns this crate red in the same bump, before a tag.
//!
//! `fs-module` exposes no list of the fields it reads, so the test reads the pinned source text (found through `cargo metadata`) and takes the key of every `get("key")` and helper call (`text_at`, `flag_at`, `list_at`, `text_of`) on the command value `c` or the parameter value `p`. Foreign code is only read, never changed.

use crate::module_commands_fields::{COMMAND, PARAM};
use std::collections::BTreeSet;
use std::process::Command;

/// Fields that `commands.toml` keeps for people and tools but the host reader ignores: the reader's own module doc names them ("every other field (`help`, `call`, ...) is ignored").
const IGNORED_BY_READER: &[&str] = &["help", "call"];

/// The text of `src/commands_json.rs` of the `fs-module` the lock file pins.
fn reader_source() -> String {
    let out = Command::new(env!("CARGO"))
        .args(["metadata", "--format-version", "1", "--locked"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo metadata starts");
    assert!(out.status.success(), "cargo metadata failed");
    let meta: serde_json::Value = serde_json::from_slice(&out.stdout).expect("metadata is JSON");
    let manifest = meta["packages"]
        .as_array()
        .and_then(|p| p.iter().find(|p| p["name"] == "fs-module"))
        .and_then(|p| p["manifest_path"].as_str())
        .expect("fs-module is in the graph");
    let path = std::path::Path::new(manifest).with_file_name("src/commands_json.rs");
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The body of each function of `src` named in `names`.
fn bodies<'a>(src: &'a str, names: &[&str]) -> Vec<&'a str> {
    let mut starts: Vec<(usize, &str)> = Vec::new();
    for marker in ["\nfn ", "\npub fn ", "\npub(crate) fn "] {
        for (at, _) in src.match_indices(marker) {
            let name = src[at + marker.len()..]
                .split(['(', '<'])
                .next()
                .unwrap_or("");
            starts.push((at, name));
        }
    }
    starts.sort_unstable();
    let mut found = Vec::new();
    for (i, (at, name)) in starts.iter().enumerate() {
        if names.contains(name) {
            let end = starts.get(i + 1).map_or(src.len(), |s| s.0);
            found.push(&src[*at..end]);
        }
    }
    assert_eq!(
        found.len(),
        names.len(),
        "a reader function moved: {names:?}"
    );
    found
}

/// Every key read on `recv` (`c` or `p`) in the given functions.
fn keys_read(src: &str, fns: &[&str], recv: char) -> BTreeSet<String> {
    let mut keys = BTreeSet::new();
    for body in bodies(src, fns) {
        let flat = body
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .replace(" .", ".")
            .replace(", \"", ",\"");
        for opener in [format!("{recv}.get(\""), format!("({recv},\"")] {
            for (at, _) in flat.match_indices(&opener) {
                let before = flat[..at].chars().last().unwrap_or(' ');
                if opener.starts_with(recv) && (before.is_alphanumeric() || before == '_') {
                    continue;
                }
                if let Some(key) = flat[at + opener.len()..].split('"').next() {
                    keys.insert(key.to_owned());
                }
            }
        }
    }
    keys
}

fn ours(list: &[crate::module_commands_fields::Field]) -> BTreeSet<String> {
    list.iter().map(|f| f.name().to_owned()).collect()
}

#[test]
fn command_fields_equal_what_the_pinned_reader_reads() {
    let src = reader_source();
    let read = keys_read(
        &src,
        &["read_commands", "read_human_only", "read_one_of"],
        'c',
    );
    assert!(
        read.contains("capability") && read.contains("expect"),
        "scanner broke: {read:?}"
    );
    let mut ours = ours(COMMAND);
    for ignored in IGNORED_BY_READER {
        assert!(
            src.contains(&format!("`{ignored}`")),
            "the reader no longer names `{ignored}` as ignored"
        );
        assert!(
            ours.remove(*ignored),
            "`{ignored}` is no command field of ours"
        );
    }
    let new_in_reader: Vec<_> = read.difference(&ours).collect();
    let unknown_to_reader: Vec<_> = ours.difference(&read).collect();
    assert!(
        new_in_reader.is_empty(),
        "the pinned reader reads command fields blueprint does not know: {new_in_reader:?}"
    );
    assert!(
        unknown_to_reader.is_empty(),
        "blueprint lists command fields the pinned reader does not know: {unknown_to_reader:?}"
    );
}

#[test]
fn param_fields_equal_what_the_pinned_reader_reads() {
    let src = reader_source();
    let read = keys_read(
        &src,
        &[
            "read_param",
            "read_default",
            "read_choices",
            "read_source",
            "read_sees",
        ],
        'p',
    );
    assert!(
        read.contains("path") && read.contains("carried"),
        "scanner broke: {read:?}"
    );
    let ours = ours(PARAM);
    let new_in_reader: Vec<_> = read.difference(&ours).collect();
    let unknown_to_reader: Vec<_> = ours.difference(&read).collect();
    assert!(
        new_in_reader.is_empty(),
        "the pinned reader reads parameter fields blueprint does not know: {new_in_reader:?}"
    );
    assert!(
        unknown_to_reader.is_empty(),
        "blueprint lists parameter fields the pinned reader does not know: {unknown_to_reader:?}"
    );
}
