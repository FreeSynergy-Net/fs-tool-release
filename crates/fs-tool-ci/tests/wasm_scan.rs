//! Pattern: Arrange-Act-Assert (the wasm32 gate, the scan: R7 tokens, gates by cfg words and default features, modules, strings and char literals).

use fs_tool_ci::wasm_check::{default_features, open_modules, os_hits};

fn toks() -> Vec<String> {
    [
        "libc::",
        "std::process::",
        "/proc",
        "std::fs::",
        "rustix",
        "std::os::",
    ]
    .iter()
    .map(ToString::to_string)
    .collect()
}

#[test]
fn w4_scan_finds_a_token_and_skips_gated_items_and_comments() {
    let text = "use std::os::unix::io::RawFd;\n// libc::getpid in a comment\n#[cfg(unix)]\nfn f() {\n    let _ = libc::getpid();\n    if x {\n        rustix::foo();\n    }\n}\nfn g() { let _ = std::process::id(); }\n";
    let hits = os_hits(text, &toks(), &[]);
    let lines: Vec<usize> = hits.iter().map(|h| h.0).collect();
    assert_eq!(lines, vec![1, 10], "{hits:?}");
}

#[test]
fn w5_a_negated_cfg_is_not_a_gate() {
    let hits = os_hits(
        "#[cfg(not(unix))]\nfn f() { let _ = libc::getpid(); }\n",
        &toks(),
        &[],
    );
    assert_eq!(hits.len(), 1);
}

#[test]
fn w11_strings_and_comments_are_no_hits_but_a_url_in_a_string_keeps_the_line() {
    let text =
        "const P: &str = \"/proc/self\";\nconst U: &str = \"https://x\"; let _ = libc::getpid();\n";
    let hits = os_hits(text, &toks(), &[]);
    assert_eq!(
        hits.iter().map(|h| h.0).collect::<Vec<_>>(),
        vec![2],
        "{hits:?}"
    );
}

#[test]
fn w12_a_gate_is_a_cfg_word_not_a_piece_of_a_string() {
    for open in [
        "#[cfg(feature = \"unix-socket\")]\nfn f() {}\nlet _ = libc::a();\n",
        "#[cfg(any(unix, target_arch = \"wasm32\"))]\nfn f() { let _ = libc::a(); }\n",
        "#[cfg(attestation)]\nfn f() { let _ = libc::a(); }\n",
    ] {
        assert_eq!(os_hits(open, &toks(), &[]).len(), 1, "{open}");
    }
    assert_eq!(
        os_hits(
            "#[cfg(all(unix, test))]\nfn f() { let _ = libc::a(); }\n",
            &toks(),
            &[]
        )
        .len(),
        0
    );
    assert_eq!(
        os_hits(
            "#[cfg(feature = \"kit\")]\nfn f() { let _ = libc::a(); }\n",
            &toks(),
            &[]
        )
        .len(),
        0
    );
}

#[test]
fn w13_a_one_line_gated_item_does_not_hide_the_next_line() {
    let hits = os_hits(
        "#[cfg(unix)] use libc::x;\nlet _ = libc::y();\n",
        &toks(),
        &[],
    );
    assert_eq!(hits.iter().map(|h| h.0).collect::<Vec<_>>(), vec![2]);
    let hits = os_hits(
        "#[cfg(unix)]\nuse libc::x;\nlet _ = libc::y();\n",
        &toks(),
        &[],
    );
    assert_eq!(hits.iter().map(|h| h.0).collect::<Vec<_>>(), vec![3]);
}

#[test]
fn w14_open_modules_leave_out_gated_declarations() {
    let text = "mod a;\n#[cfg(feature = \"kit\")]\npub mod kit;\n#[cfg(unix)] mod u;\npub mod b;\n";
    assert_eq!(
        open_modules(text, &[]),
        vec!["a".to_string(), "b".to_string()]
    );
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(ToString::to_string).collect()
}

#[test]
fn w19_a_default_feature_is_open_and_a_non_default_one_is_a_gate() {
    let text = "#[cfg(feature = \"std\")]\nfn now() { let _ = libc::a(); }\n#[cfg(feature = \"kit\")]\nfn k() { let _ = libc::b(); }\n";
    let with_std = os_hits(text, &toks(), &names(&["default", "std"]));
    assert_eq!(
        with_std.iter().map(|h| h.0).collect::<Vec<_>>(),
        vec![2],
        "{with_std:?}"
    );
    assert_eq!(
        os_hits(text, &toks(), &[]).len(),
        0,
        "no default feature: both are gates"
    );
    let modules = "#[cfg(feature = \"std\")]\nmod clock;\n#[cfg(feature = \"kit\")]\nmod kit;\n";
    assert_eq!(
        open_modules(modules, &names(&["std"])),
        vec!["clock".to_string()]
    );
}

#[test]
fn w20_default_features_are_closed_over_what_they_switch_on() {
    let manifest = "[package]\nname = \"x\"\n[features]\ndefault = [\"std\"]\nstd = [\"alloc\", \"dep:serde\", \"serde/std\"]\nalloc = []\nkit = []\n";
    let d = default_features(manifest).expect("parses");
    for f in ["default", "std", "alloc"] {
        assert!(d.contains(&f.to_string()), "{f} in {d:?}");
    }
    assert!(!d.contains(&"kit".to_string()));
    assert_eq!(
        default_features("[package]\nname = \"x\"\n")
            .expect("parses")
            .len(),
        0
    );
    assert!(default_features("[package\nname").is_err());
}

#[test]
fn w23_char_literals_and_raw_strings_do_not_cut_the_line() {
    let text =
        "let q = '\"'; let _ = libc::a();\nlet r = r#\"libc::b \" x\"#; let _ = libc::c();\n";
    let hits = os_hits(text, &toks(), &[]);
    assert_eq!(
        hits.iter().map(|h| h.0).collect::<Vec<_>>(),
        vec![1, 2],
        "{hits:?}"
    );
}
