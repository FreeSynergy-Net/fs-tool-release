//! Pattern: none (test). Gate `english-names` on the flow files in the structural TOML form: the same kinds of name as the YAML
//! text, a quoted key or an inline table is seen, a broken or unknown shape is an error (never a silent gap).

use std::fs;
use std::path::Path;

use fs_tool_ci::english_names::{
    CallTargets, CaseLabels, InputKeys, NameKind, StepIds, Subfields, WithKeys,
};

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

#[test]
fn a_toml_flow_with_a_quoted_key_or_an_inline_table_is_seen_and_a_broken_one_is_an_error() {
    let d = tempfile::tempdir().unwrap();
    put(
        d.path(),
        "workflows/a.toml",
        "[[do]]\n[do.\"freigabe\"]\nwith = { \"kern\" = 1, modul = 2 }\nset = { zaehler = 1 }\n",
    );
    assert_eq!(names(&WithKeys, d.path()), ["kern", "modul"]);
    assert_eq!(names(&StepIds, d.path()), ["freigabe"]);
    assert!(names(&Subfields, d.path()).contains(&"zaehler".to_string()));
    put(d.path(), "workflows/a.toml", "[[do]]\n[do.a]\n[do.b]\n");
    assert!(
        StepIds.names(d.path()).is_err(),
        "a step with two ids is no flow"
    );
    put(d.path(), "workflows/a.toml", "do = [ \n");
    assert!(
        WithKeys.names(d.path()).is_err(),
        "a broken file is an error, not a gap"
    );
}

#[test]
fn a_step_may_be_called_switch_or_with() {
    let d = tempfile::tempdir().unwrap();
    put(
        d.path(),
        "workflows/a.toml",
        "[[do]]\n[do.switch]\n\n[[do.switch.switch]]\n[do.switch.switch.lesen]\nthen = \"end\"\n",
    );
    assert_eq!(names(&StepIds, d.path()), ["switch"]);
    assert_eq!(names(&CaseLabels, d.path()), ["lesen"]);
}
