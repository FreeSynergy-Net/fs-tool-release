#![cfg(unix)]
mod support;
use std::fs;
#[test]
fn dump_views() {
    let out = std::path::Path::new("/srv/FreeSynergy/.scratch/c15/view-dump");
    fs::create_dir_all(out).unwrap();
    for f in support::workflows::FILES {
        fs::write(out.join(format!("{f}.yaml")), support::workflows::read(f)).unwrap();
    }
}
