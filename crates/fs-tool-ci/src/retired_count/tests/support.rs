//! Pattern: none (test support). Real git repos with an origin in a scratch folder and a fake `gh` that prints the org listing.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::retired_count::{run, RetiredCountArgs};

// ---- the command over real git repos and a fake `gh` that prints the org listing

pub fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.org",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .expect("git")
        .status
        .success();
    assert!(ok, "git {args:?} failed in {}", dir.display());
}

pub fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    dir
}

/// An origin `<base>/origins/FreeSynergy-Net/<name>` whose main holds `files`, and a clone of it in `<base>/clones/<name>` (the origin URL ends with the slug).
pub fn repo(base: &Path, name: &str, files: &[(&str, &str)]) -> PathBuf {
    let origin = base.join("origins/FreeSynergy-Net").join(name);
    std::fs::create_dir_all(&origin).expect("mkdir");
    git(&origin, &["init", "-q", "-b", "main"]);
    for (path, text) in files {
        let full = origin.join(path);
        std::fs::create_dir_all(full.parent().expect("parent")).expect("mkdir");
        std::fs::write(full, text).expect("write");
    }
    git(&origin, &["add", "-A"]);
    git(&origin, &["commit", "-q", "-m", "init", "--allow-empty"]);
    let clone = base.join("clones").join(name);
    std::fs::create_dir_all(clone.parent().expect("parent")).expect("mkdir");
    git(
        base,
        &[
            "clone",
            "-q",
            origin.to_str().expect("utf8"),
            clone.to_str().expect("utf8"),
        ],
    );
    clone
}

pub fn slug(name: &str) -> String {
    format!("FreeSynergy-Net/{name}")
}

/// Runs the command with the repo file `lines` and an org listing of `(name, archived)`.
pub fn count(base: &Path, lines: &[String], org: &[(&str, bool)]) -> i32 {
    let list = base.join("repos.tsv");
    std::fs::write(&list, lines.join("\n")).expect("list");
    let listing: Vec<serde_json::Value> = org
        .iter()
        .map(|(n, a)| serde_json::json!({"full_name": slug(n), "archived": a}))
        .collect();
    std::fs::write(
        base.join("org.json"),
        serde_json::json!([listing]).to_string(),
    )
    .expect("org");
    let gh = base.join("gh");
    std::fs::write(&gh, "#!/bin/sh\ncat \"$(dirname \"$0\")/org.json\"\n").expect("gh");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    }
    run(&RetiredCountArgs::for_test(list, gh, base.join("origins")))
}

pub fn line(name: &str, checkout: &Path) -> String {
    format!("{}\t{}", slug(name), checkout.display())
}
