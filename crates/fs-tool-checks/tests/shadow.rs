use fs_tool_checks::land::shadow::{guarded_paths, report};

fn words(items: &[&str]) -> Vec<String> {
    items.iter().map(ToString::to_string).collect()
}

#[test]
fn guarded_paths_keep_only_the_named_repo() {
    let text = "[[guarded-file]]\nrepo = \"FreeSynergy-Net/a\"\npath = \"x/\"\nreason = \"r\"\n[[guarded-file]]\nrepo = \"FreeSynergy-Net/b\"\npath = \"y\"\nreason = \"r\"\n";
    let set = guarded_paths(text, "a").unwrap();
    assert_eq!(set.into_iter().collect::<Vec<_>>(), vec!["x/".to_string()]);
}

#[test]
fn a_bad_security_list_is_an_error() {
    assert!(guarded_paths("[[guarded-file]\n", "a").is_err());
}

#[test]
fn a_missing_argument_is_not_carried_with_its_name() {
    let line = report(&words(&["--repo", "."]));
    assert!(line.starts_with("NOT-CARRIED "), "{line}");
}

#[test]
fn a_missing_security_list_file_is_not_carried() {
    let line = report(&words(&["--guarded-from", "/nonexistent"]));
    assert!(line.starts_with("NOT-CARRIED "), "{line}");
    assert!(line.contains("security list cannot be read"), "{line}");
}

#[test]
fn a_non_number_is_not_carried_and_named() {
    // any readable TOML file holds no `[[guarded-file]]` entry: the manifest of this crate stands in for the list
    let list = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
    let line = report(&words(&[
        "--guarded-from",
        list,
        "--guarded-repo",
        "x",
        "--rows-yes",
        "many",
    ]));
    assert_eq!(line, "NOT-CARRIED argument --rows-yes is not a number");
}
