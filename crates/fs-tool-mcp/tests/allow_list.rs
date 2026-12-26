//! The allow-list file: what it refuses, and that the shipped file reads.

use fs_tool_mcp::allow_list::parse;

#[test]
fn the_shipped_file_reads_and_names_the_auto_push_dry_runs() {
    let list = parse(include_str!("../../../data/mcp-workflows.toml")).unwrap();
    let names: Vec<&str> = list.iter().map(|w| w.name.as_str()).collect();
    assert_eq!(names, ["auto-push-dry-run", "auto-push-dry-run-repo"]);
    assert!(
        list.iter().all(|w| w.run.contains(&"--dry-run".to_owned())),
        "today the chain has no live mode"
    );
}

fn refused(text: &str) -> &'static str {
    parse(text).unwrap_err().code
}

#[test]
fn a_file_with_a_wrong_shape_is_refused() {
    let head = "[[workflow]]\nname = \"a\"\ndescription = \"d\"\n";
    assert_eq!(refused("[[workflow]]\nname = \"a\""), "allow-list-bad");
    assert_eq!(refused(&format!("{head}run = []\n")), "allow-list-bad");
    assert_eq!(
        refused(&format!("{head}run = [\"/bin/ls\"]\n")),
        "allow-list-bad"
    );
    assert_eq!(
        refused(&format!("{head}run = [\"x\", \"--{{p}}\"]\n")),
        "allow-list-bad"
    );
    assert_eq!(
        refused(&format!("{head}run = [\"x\", \"{{p}}\"]\n")),
        "allow-list-bad"
    );
    assert_eq!(
        refused(&format!("{head}run = [\"x\"]\nwrites = true\n")),
        "allow-list-bad"
    );
    assert_eq!(
        refused(&format!("{head}run = [\"x\"]\n{head}run = [\"x\"]\n")),
        "allow-list-bad"
    );
    let choice = format!(
        "{head}run = [\"x\", \"{{p}}\"]\n[[workflow.param]]\nname = \"p\"\nkind = \"choice\"\n"
    );
    assert_eq!(refused(&choice), "allow-list-bad");
    assert_eq!(
        refused("[[workflow]]\nname = \"a b\"\ndescription = \"d\"\nrun = [\"x\"]\n"),
        "allow-list-bad"
    );
}

#[test]
fn a_writing_workflow_may_switch_the_dry_run_gate_off_in_the_file() {
    let text = "[[workflow]]\nname = \"a\"\ndescription = \"d\"\nrun = [\"x\"]\nwrites = true\nrequire_dry_run = false\n";
    let list = parse(text).unwrap();
    assert!(list[0].writes && !list[0].require_dry_run);
}
