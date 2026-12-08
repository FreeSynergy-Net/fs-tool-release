#![cfg(target_os = "linux")]
//! Pattern: none (test). The command of a program package: `/usr/bin/fs-<name>` is a link to `fs-starter` (read back with the system `rpm -qp`),
//! the host it needs is at least the first one that reads the name it was called by, and the host keeps its own name.
mod common;
use common::{data, have_rpm, make_demo, rpm, scratch};
use fs_blueprint::package_rpm::program_spec;
use fs_blueprint::Blueprint;

#[test]
fn the_package_carries_the_command_as_a_link_to_the_starter() {
    if !have_rpm() {
        return;
    }
    let f = make_demo(&scratch("cmd-link"), &[]);
    let list = rpm(&["-qplv"], &f);
    let commands: Vec<&str> = list.lines().filter(|l| l.contains("/usr/bin/")).collect();
    assert_eq!(commands.len(), 1, "{list}");
    assert!(commands[0].starts_with("lrwxrwxrwx"), "{list}");
    assert!(
        commands[0].ends_with(" /usr/bin/fs-demo -> fs-starter"),
        "{list}"
    );
    // the starter that reads `argv[0]`
    let req = rpm(&["-qpR"], &f);
    assert!(req.lines().any(|l| l == "fs-starter >= 0.0.14"), "{req}");
}

#[test]
fn the_name_of_the_host_is_never_linked() {
    let folder = data("ok");
    let text = std::fs::read_to_string(folder.join("scaffold.toml")).unwrap();
    let mut bp = Blueprint::from_toml(&text).unwrap();
    bp.program.name = "starter".into();
    let said = program_spec(&bp, &folder, None, "1").err().unwrap();
    assert!(said.contains("/usr/bin/fs-starter is the host"), "{said}");
}
