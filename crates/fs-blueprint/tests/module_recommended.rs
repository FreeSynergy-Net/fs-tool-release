//! `[[module]] recommended = true` (cut "several sources per view", rule 7, SS-3): TOML bool only, kind `standard` only, a required row beats a
//! recommended one, the program package carries `Recommends:` instead of `Requires:`, and a recommended module feeds no place's `source`.
mod support;
use fs_blueprint::package_rpm::program_spec;
use fs_blueprint::rpm_spec::ReqKind;
use fs_blueprint::{check_source, Blueprint, Rules};
use std::path::Path;
use support::{FakeCatalog, FakeView};

const OK: &str = include_str!("data/repos/ok/scaffold.toml");
const BOARD: &str = "name = \"board\"\nkind = \"component\"\nversion = \"0.0.29\"\n";

/// The demo blueprint with its one `[[module]]` replaced by `rows` (each: name, kind, recommended).
fn with_rows(rows: &[(&str, &str, bool)]) -> String {
    let rows: Vec<String> = rows
        .iter()
        .map(|(name, kind, weak)| {
            let weak = if *weak { "recommended = true\n" } else { "" };
            format!("name = \"{name}\"\nkind = \"{kind}\"\nversion = \"0.1.0\"\n{weak}")
        })
        .collect();
    let text = OK.replace(BOARD, &rows.join("\n[[module]]\n"));
    assert_ne!(text, OK, "the demo blueprint changed");
    text
}

fn deps(text: &str) -> Vec<(String, Option<String>, ReqKind)> {
    let bp = Blueprint::from_toml(text).unwrap();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/repos/ok");
    program_spec(&bp, &folder, None, "1")
        .unwrap()
        .requires
        .into_iter()
        .filter(|r| r.name.starts_with("fs-module-"))
        .map(|r| (r.name, r.at_least, r.kind))
        .collect()
}

fn dep(name: &str, kind: ReqKind) -> (String, Option<String>, ReqKind) {
    (format!("fs-module-{name}"), Some("0.1.0".into()), kind)
}

#[test]
fn a_recommended_module_is_a_recommends_and_every_other_stays_a_requires() {
    let text = with_rows(&[("event", "standard", false), ("planning", "standard", true)]);
    assert_eq!(
        deps(&text),
        [
            dep("event", ReqKind::Requires),
            dep("planning", ReqKind::Recommends)
        ]
    );
}

#[test]
fn a_required_row_beats_a_recommended_one_in_either_order() {
    for rows in [[false, true], [true, false]] {
        let text = with_rows(&rows.map(|w| ("planning", "standard", w)));
        assert_eq!(
            deps(&text),
            [dep("planning", ReqKind::Requires)],
            "{rows:?}"
        );
        let bp = Blueprint::from_toml(&text).unwrap();
        assert!(!bp.only_recommended("planning"));
    }
}

#[test]
fn a_component_row_of_the_same_name_requires_nothing_and_an_unknown_name_is_not_recommended() {
    let text = with_rows(&[("board", "component", false), ("board", "standard", true)]);
    assert_eq!(deps(&text), [dep("board", ReqKind::Recommends)]);
    let bp = Blueprint::from_toml(&text).unwrap();
    assert!(bp.only_recommended("board"));
    assert!(!bp.only_recommended("ghost"));
}

#[test]
fn the_value_is_a_toml_bool_only_and_false_is_not_written() {
    for bad in ["\"true\"", "1"] {
        let text = OK.replace(BOARD, &format!("{BOARD}recommended = {bad}\n"));
        assert!(Blueprint::from_toml(&text).is_err(), "{bad}");
    }
    let off = OK.replace(BOARD, &format!("{BOARD}recommended = false\n"));
    let off = Blueprint::from_toml(&off).unwrap();
    assert_eq!(off, Blueprint::from_toml(OK).unwrap());
    let written = toml::to_string(&off.module[0]).unwrap();
    assert!(!written.contains("recommended"), "{written}");
}

/// The codes about `recommended` for the blueprint `text` with the layout `layout`.
fn findings(text: &str, layout: &str) -> Vec<String> {
    let mut repo = FakeView::default();
    repo.files.insert("forms/demo.toml".into());
    repo.contents
        .insert("forms/demo.toml".into(), layout.into());
    check_source(text, &FakeCatalog, &repo, &Rules::projekt())
        .errors
        .iter()
        .map(ToString::to_string)
        .filter(|e| e.starts_with("module-recommended"))
        .collect()
}

#[test]
fn only_a_standard_module_can_be_recommended() {
    for kind in ["component", "toolkit"] {
        let text = with_rows(&[("planning", kind, true)]);
        assert_eq!(
            findings(&text, ""),
            [format!(
                "module-recommended-kind{{module=planning, kind={kind}}}"
            )]
        );
        assert_eq!(
            findings(&with_rows(&[("planning", kind, false)]), "").len(),
            0
        );
    }
    assert_eq!(
        findings(&with_rows(&[("planning", "standard", true)]), "").len(),
        0
    );
}

/// Two sources (1 event, 2 planning; the key `n` says the opposite on purpose: the host counts by position) and one page with `places`.
fn layout(places: &str) -> String {
    format!(
        "[[source]]\nn = 2\ncontract = \"event@>=0.1, <0.2\"\n[[source]]\nn = 1\ncontract = \"planning@>=0.1, <0.2\"\n\
         [[action]]\nsource = 2\ncommand = \"task.done\"\n[[menu]]\nsource = 2\n[[page]]\n{places}"
    )
}

fn feeds(source: u32) -> String {
    format!(
        "module-recommended-feeds-place{{path=forms/demo.toml, module=planning, source={source}}}"
    )
}

fn calendar() -> String {
    with_rows(&[("event", "standard", false), ("planning", "standard", true)])
}

#[test]
fn a_recommended_module_as_also_source_action_or_menu_is_in_order() {
    let ok = layout(
        "[[page.place]]\nblock = \"calendar-grid\"\nsource = 1\nalso = [2]\n\
         [[page.place]]\nblock = \"empty-state\"\n",
    );
    assert_eq!(findings(&calendar(), &ok).len(), 0);
}

#[test]
fn a_place_a_nested_place_or_a_binding_that_reads_it_is_refused_once_per_source() {
    for places in [
        "[[page.place]]\nblock = \"list\"\nsource = 2\n[[page.place]]\nblock = \"list\"\nsource = 2\n",
        "[[page.place]]\nframe = \"split\"\n[[page.place.place]]\nframe = \"split\"\n\
         [[page.place.place.place]]\nblock = \"list\"\nsource = 2\n",
        "[[page.place]]\nblock = \"board\"\nsource = 1\n[[page.place.bind]]\nslot = \"columns\"\ngrouping = \"list\"\nsource = 2\n",
    ] {
        assert_eq!(findings(&calendar(), &layout(places)), [feeds(2)], "{places}");
    }
}

#[test]
fn a_block_without_a_source_reads_the_first_one_a_frame_reads_none() {
    let first = with_rows(&[("event", "standard", true)]);
    let block = layout("[[page.place]]\nblock = \"empty-state\"\n");
    let found = findings(&first, &block);
    assert_eq!(found, [feeds(1).replace("planning", "event")]);
    let frame = layout("[[page.place]]\nframe = \"split\"\n");
    assert_eq!(findings(&first, &frame).len(), 0);
}

#[test]
fn the_same_places_are_in_order_when_the_module_is_required() {
    let required = with_rows(&[
        ("event", "standard", false),
        ("planning", "standard", false),
    ]);
    let places = "[[page.place]]\nblock = \"list\"\nsource = 2\n";
    assert_eq!(findings(&required, &layout(places)).len(), 0);
}
