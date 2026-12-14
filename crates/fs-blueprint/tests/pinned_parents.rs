//! Pattern: Specification by example (MS-3b: the parent catalog of a kind of another module comes from a `[[parents]]` pin of `commands.toml`, resolved by module and version in a store and digest-checked; `--parent FILE` is a local-dev override the CI never uses).
mod common;
use common::{cli, have_rpm, scratch};
use fs_blueprint::emit::header::sha256_hex;
use fs_blueprint::module_commands::emit;
use fs_blueprint::parent_source::{CiSignal, ParentSource};
use std::path::{Path, PathBuf};
use std::process::Command;

const PARENT: &str = r#"
module = "calendar"
contract = "calendar"
contract_version = "0.1.0"
[[commands]]
capability = "event.find"
object = "Event"
activity = "Read"
[[kinds]]
kind = "events"
object = "Event"
extends = ["Object"]
field = [{ name = "start", basic = "dateTime", required = true, label = "event.start" }]
"#;

fn child(pins: &str) -> String {
    format!(
        r#"
module = "festival"
contract = "festival"
contract_version = "0.1.0"
{pins}
[[commands]]
capability = "fair.find"
object = "Fair"
activity = "Read"
[[kinds]]
kind = "fairs"
object = "Fair"
extends = ["Event"]
field = [{{ name = "stalls", basic = "integer", label = "fair.stalls" }}]
"#
    )
}

fn pin(version: &str, digest: &str) -> String {
    format!("[[parents]]\nmodule = \"calendar\"\nversion = \"{version}\"\ndigest = \"{digest}\"\n")
}

/// A store holding the published catalog of `calendar` 1.0.0 (and a copy under 1.0.1), the text, and a child folder.
struct World {
    folder: PathBuf,
    store: PathBuf,
}

fn world(name: &str, pins: impl Fn(&str) -> String) -> World {
    let root = scratch(name);
    let (folder, store) = (root.join("child"), root.join("store"));
    let published = emit(PARENT, "1.0.0").unwrap();
    for v in ["1.0.0", "1.0.1"] {
        let dir = store.join("calendar").join(v);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("commands.json"), &published).unwrap();
    }
    let digest = sha256_hex(&published).unwrap();
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("commands.toml"), child(&pins(&digest))).unwrap();
    World { folder, store }
}

fn path(p: &Path) -> &str {
    p.to_str().unwrap()
}

fn commands(w: &World, more: &[&str]) -> (i32, String) {
    let mut words = vec!["commands", path(&w.folder), "--pkg-version", "1.0.0"];
    words.extend_from_slice(more);
    let (code, o, e) = cli(&words);
    (code, format!("{o}{e}"))
}

/// The real binary with the CI signal set or removed: the process environment is never changed in a test.
fn binary(w: &World, ci: Option<&str>, more: &[&str]) -> (i32, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_fs-blueprint"));
    c.env_remove("CI").env_remove("GITHUB_ACTIONS");
    if let Some(v) = ci {
        c.env("CI", v);
    }
    let o = c
        .args(["commands", path(&w.folder), "--pkg-version", "1.0.0"])
        .args(more)
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    (o.status.code().unwrap(), text)
}

#[test]
fn a_pinned_parent_from_the_store_resolves_the_kinds() {
    let w = world("ok", |d| pin("1.0.0", d));
    let (code, text) = commands(&w, &["--parents-dir", path(&w.store)]);
    assert_eq!(code, 0, "{text}");
    let json = std::fs::read_to_string(w.folder.join("catalog/commands.json")).unwrap();
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    let names: Vec<_> = v["kinds"][0]["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["name"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(names, ["id", "published", "updated", "start", "stalls"]);
    assert!(v.get("parents").is_none(), "a pin is build-time data");
    let (code, text) = commands(&w, &["--check", "--parents-dir", path(&w.store)]);
    assert_eq!(code, 0, "{text}");
}

#[test]
fn a_digest_that_differs_is_refused() {
    let w = world("digest", |_| pin("1.0.0", &"0".repeat(64)));
    let (code, text) = commands(&w, &["--parents-dir", path(&w.store)]);
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("parent-digest"), "{text}");
    assert!(!w.folder.join("catalog/commands.json").exists());
    // a changed catalog in the store is refused the same way
    let ok = world("digest-file", |d| pin("1.0.0", d));
    let file = ok.store.join("calendar/1.0.0/commands.json");
    let changed = std::fs::read_to_string(&file)
        .unwrap()
        .replace("start", "begin");
    std::fs::write(&file, changed).unwrap();
    let (code, text) = commands(&ok, &["--parents-dir", path(&ok.store)]);
    assert_eq!((code, text.contains("parent-digest")), (1, true), "{text}");
}

#[test]
fn without_an_entry_the_parent_is_unknown() {
    let w = world("noentry", |_| String::new());
    let (code, text) = commands(&w, &["--parents-dir", path(&w.store)]);
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("unknown-parent"), "{text}");
}

#[test]
fn a_pin_the_store_does_not_hold_or_without_a_store_is_refused() {
    let w = world("missing", |d| pin("2.0.0", d));
    let (code, text) = commands(&w, &["--parents-dir", path(&w.store)]);
    assert_eq!((code, text.contains("parent-missing")), (1, true), "{text}");
    let (code, text) = commands(&w, &[]);
    assert_eq!(
        (code, text.contains("parent-store-missing")),
        (1, true),
        "{text}"
    );
}

#[test]
fn a_catalog_that_names_another_version_is_refused() {
    // the file of 1.0.0 stands under 1.0.1 with its right digest: version and path disagree
    let w = world("identity", |d| pin("1.0.1", d));
    let (code, text) = commands(&w, &["--parents-dir", path(&w.store)]);
    assert_eq!(
        (code, text.contains("parent-identity")),
        (1, true),
        "{text}"
    );
}

#[test]
fn a_bad_row_or_a_module_pinned_twice_is_refused() {
    let w = world("twice", |d| {
        format!("{}{}", pin("1.0.0", d), pin("1.0.1", d))
    });
    let (code, text) = commands(&w, &["--parents-dir", path(&w.store)]);
    assert_eq!(
        (code, text.contains("parent-duplicate")),
        (1, true),
        "{text}"
    );
    let w = world("short", |_| pin("1.0.0", "abc"));
    let (code, text) = commands(&w, &["--parents-dir", path(&w.store)]);
    assert_eq!((code, text.contains("parent-invalid")), (1, true), "{text}");
}

#[test]
fn the_parent_override_is_refused_in_the_ci_and_accepted_locally() {
    let w = world("override", |_| String::new());
    let file = w.store.join("calendar/1.0.0/commands.json");
    let given = ["--parent", path(&file)];
    for ci in ["true", "1", "yes"] {
        let (code, text) = binary(&w, Some(ci), &given);
        assert_eq!(code, 2, "{text}");
        assert!(text.contains("parent-override-ci"), "{text}");
    }
    assert!(!w.folder.join("catalog/commands.json").exists());
    for local in [None, Some("false"), Some("0"), Some("")] {
        let (code, text) = binary(&w, local, &given);
        assert_eq!(code, 0, "{local:?}: {text}");
    }
    assert!(w.folder.join("catalog/commands.json").exists());
}

struct Said(bool);
impl CiSignal for Said {
    fn is_ci(&self) -> bool {
        self.0
    }
}

#[test]
fn the_source_says_the_ci_through_its_signal() {
    let file = PathBuf::from("any.json");
    let refused = ParentSource::new(&Said(true)).add_override(file.clone());
    assert_eq!(refused.unwrap_err().code(), "parent-override-ci");
    assert!(ParentSource::new(&Said(false)).add_override(file).is_ok());
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "rpm packaging is built on Linux only (as package_module.rs)"
)]
fn the_pins_reach_the_module_package() {
    if !have_rpm() {
        return;
    }
    let w = world("package", |d| pin("1.0.0", d));
    let (code, text) = commands(&w, &["--parents-dir", path(&w.store)]);
    assert_eq!(code, 0, "{text}");
    for (f, t) in [
        ("catalog/forms.json", "{}"),
        ("catalog/settings.toml", "version = \"0.1\"\nsetting = []\n"),
        ("metainfo.xml", "<component/>"),
        ("LICENSE-MIT", "MIT"),
        ("LICENSE-APACHE", "Apache"),
        ("service", "\u{7f}ELF"),
    ] {
        std::fs::write(w.folder.join(f), t).unwrap();
    }
    let out = w.folder.join("out");
    let service = w.folder.join("service");
    let make = |more: &[&str]| {
        let mut words = vec![
            "package",
            "module",
            path(&w.folder),
            "--name",
            "festival",
            "--pkg-version",
            "1.0.0",
            "--binary",
            path(&service),
            "--arch",
            "x86_64",
            "--out",
            path(&out),
        ];
        words.extend_from_slice(more);
        let (code, o, e) = cli(&words);
        (code, format!("{o}{e}"))
    };
    let (code, text) = make(&["--parents-dir", path(&w.store)]);
    assert_eq!(code, 0, "{text}");
    // without the pinned parent the package is refused, as the build is
    let (code, text) = make(&[]);
    assert_ne!(code, 0, "{text}");
    assert!(text.contains("parent-store-missing"), "{text}");
}
