//! Pattern: Arrange-Act-Assert (stop rule 3a, a library crate that only wraps data: its items are `include_str!` / `include_bytes!` of a file that is no Rust source).

mod support;

use support::*;

#[test]
fn a_crate_whose_items_only_include_data_is_found() {
    let wrapper = one_crate(
        "//! Pattern: none.\npub const COMMANDS: &str = include_str!(\"../commands.toml\");\npub fn forms() -> &'static str { include_str!(\"../forms.json\") }\npub static ICON: &[u8] = include_bytes!(\"../icon.png\");\n",
    );
    assert_eq!(items("data-only-crate", &read(&wrapper, 1)), ["crate"]);
}

#[test]
fn a_crate_with_code_or_a_rust_include_is_not() {
    let code = one_crate(
        "//! Pattern: none.\npub const COMMANDS: &str = include_str!(\"../commands.toml\");\npub fn run(x: u32) -> u32 { x + 1 }\n",
    );
    assert_eq!(
        items("data-only-crate", &read(&code, 1)),
        Vec::<String>::new()
    );
    let rust = one_crate("//! Pattern: none.\npub const SRC: &str = include_str!(\"other.rs\");\n");
    assert_eq!(
        items("data-only-crate", &read(&rust, 2)),
        Vec::<String>::new()
    );
    let empty = one_crate("//! Pattern: none.\nuse std::fmt;\n");
    assert_eq!(
        items("data-only-crate", &read(&empty, 3)),
        Vec::<String>::new()
    );
}

#[test]
fn a_binary_crate_and_a_wrapper_that_calls_a_function_are_not() {
    let bin = checkout(&[
        ("Cargo.toml", "[package]\nname = \"x\"\n"),
        (
            "src/main.rs",
            "const C: &str = include_str!(\"../c.toml\");\nfn main() { println!(\"{C}\"); }\n",
        ),
    ]);
    assert_eq!(
        items("data-only-crate", &read(&bin, 1)),
        Vec::<String>::new()
    );
    let parsed = one_crate(
        "//! Pattern: none.\npub fn commands() -> Vec<String> { include_str!(\"../c.toml\").lines().map(String::from).collect() }\n",
    );
    assert_eq!(
        items("data-only-crate", &read(&parsed, 2)),
        Vec::<String>::new(),
        "a function that does something with the text is code"
    );
}

#[test]
fn code_inside_an_inline_module_is_code_and_a_test_module_is_not() {
    let hidden = one_crate(
        "//! Pattern: none.\npub const C: &str = include_str!(\"../c.toml\");\npub mod logic { pub fn run(x: u32) -> u32 { x + 1 } }\n",
    );
    assert_eq!(
        items("data-only-crate", &read(&hidden, 1)),
        Vec::<String>::new(),
        "the code sits in an inline module"
    );
    let nested = one_crate(
        "//! Pattern: none.\npub mod data { pub const C: &str = include_str!(\"../c.toml\"); }\n#[cfg(test)]\nmod tests { fn t() { assert!(true); } }\n",
    );
    assert_eq!(
        items("data-only-crate", &read(&nested, 2)),
        ["crate"],
        "a handout in an inline module counts, a test module is no code"
    );
}

#[test]
fn a_cfg_all_test_module_is_no_code_either() {
    let lib = one_crate(
        "//! Pattern: none.\npub const C: &str = include_str!(\"../c.toml\");\n#[cfg(all(test, unix))]\nmod tests { fn t() { assert!(true); } }\n",
    );
    assert_eq!(items("data-only-crate", &read(&lib, 1)), ["crate"]);
}
