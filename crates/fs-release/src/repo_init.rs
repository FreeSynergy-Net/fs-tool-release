//! Pattern: Template Method (the callers of a NEW repo are the examples of `examples/callers`, embedded, with the ref and the name filled in; nothing is hand-copied).
//!
//! `fs-release repo-init <checkout> --kind library --name <repo> --ref <40-hex sha of fs-tool-release main>`: writes `.github/workflows/{check,windows,release}.yml`
//! (CI on every push, Windows always on, the library release) and `.fs/release.toml` (which runs a landing needs) into a checkout. It never overwrites a file. The files ride in the FIRST reviewed
//! branch of the repo, so the push of that branch runs them and the landing finds its green run: nobody creates `main` or a run by hand.

use std::fs;
use std::path::{Path, PathBuf};

use clap::Args;

const CHECK: &str = include_str!("../../../examples/callers/check.yml");
const WINDOWS: &str = include_str!("../../../examples/callers/windows.yml");
const RELEASE: &str = include_str!("../../../examples/callers/library-release.yml");
/// The profile a repo of this kind asks of a landing: the check and the Windows run (CLAUDE.md section 4, Windows always on).
const PROFILE: &str = "# What a landing of this repo asks (read from the commit by `fs-release-chain`): these workflows have a green run at the head.\nrequired = [\"check\", \"windows\"]\n";

/// What to write and where: `(path below the checkout, content)`.
///
/// # Errors
/// A text when `reference` is not a full 40-digit lowercase hex commit, or `name` is not a repository name (`[a-z0-9-]`, `fs-` first).
pub fn files(name: &str, reference: &str) -> Result<Vec<(&'static str, String)>, String> {
    if reference.len() != 40
        || !reference
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(format!(
            "--ref must be a full 40-digit commit sha of fs-tool-release main, found {reference:?}"
        ));
    }
    let name_ok = name.starts_with("fs-")
        && name.len() > 3
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if !name_ok {
        return Err(format!(
            "--name must be the repository name (`fs-...`, lowercase), found {name:?}"
        ));
    }
    Ok(vec![
        (".github/workflows/check.yml", pin(CHECK, reference)),
        (".github/workflows/windows.yml", pin(WINDOWS, reference)),
        (
            ".github/workflows/release.yml",
            pin(RELEASE, reference).replace("name: fs-components", &format!("name: {name}")),
        ),
        (".fs/release.toml", PROFILE.to_string()),
    ])
}

/// Every `uses: FreeSynergy-Net/fs-tool-release/...@<anything>` gets the sha (the same rule as `scripts/pin-refs.sh`, which only raises existing pins).
fn pin(text: &str, reference: &str) -> String {
    text.lines()
        .map(|l| {
            match (
                l.contains("uses: FreeSynergy-Net/fs-tool-release/"),
                l.find('@'),
            ) {
                (true, Some(at)) => {
                    let tail = l[at + 1..]
                        .find(|c: char| c.is_whitespace())
                        .map_or("", |i| &l[at + 1 + i..]);
                    // the placeholder comment of the example ("replace by the reviewed SHA") is done by this very run
                    let tail = if tail.contains("# replace") { "" } else { tail };
                    format!("{}@{reference}{tail}", &l[..at])
                }
                _ => l.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

/// `repo-init`: the CI callers of a new repo, from the examples.
#[derive(Args, Clone)]
pub struct RepoInitArgs {
    /// The checkout of the new repo.
    #[arg(default_value = ".")]
    dir: PathBuf,
    /// The kind of repo (only `library`: libraries, format packages and modules without a program).
    #[arg(long, default_value = "library")]
    kind: String,
    /// The repository name (`fs-format-okf`), put into the release title.
    #[arg(long)]
    name: String,
    /// The full sha of a reviewed state of fs-tool-release main (never a branch name).
    #[arg(long = "ref")]
    reference: String,
}

impl RepoInitArgs {
    /// The arguments of a run into `dir` (the tests build them without a command line).
    #[must_use]
    pub fn for_test(dir: &Path, name: &str, reference: &str) -> Self {
        Self {
            dir: dir.to_path_buf(),
            kind: "library".into(),
            name: name.into(),
            reference: reference.into(),
        }
    }
}

/// Runs the command; the result is the exit code (0 written, 2 refused, nothing is written then).
#[must_use]
pub fn run(a: &RepoInitArgs) -> i32 {
    match go(a) {
        Ok(n) => {
            println!("repo-init: {n} files written below {}", a.dir.display());
            0
        }
        Err(e) => {
            eprintln!("fs-release repo-init: {e}");
            2
        }
    }
}

fn go(a: &RepoInitArgs) -> Result<usize, String> {
    if a.kind != "library" {
        return Err(format!("kind {:?} is not known (only `library`)", a.kind));
    }
    let list = files(&a.name, &a.reference)?;
    for (path, _) in &list {
        if a.dir.join(path).exists() {
            return Err(format!(
                "{path} exists already: nothing is overwritten, nothing was written"
            ));
        }
    }
    for (path, content) in &list {
        write(&a.dir.join(path), content)?;
    }
    Ok(list.len())
}

fn write(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    fs::write(path, content).map_err(|e| format!("{}: {e}", path.display()))
}
