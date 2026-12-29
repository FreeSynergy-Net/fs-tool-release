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

/// A repository or crate name: `fs-`, then lowercase letters, digits and dashes.
#[must_use]
pub(crate) fn name_ok(name: &str) -> bool {
    name.starts_with("fs-")
        && name.len() > 3
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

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
    if !name_ok(name) {
        return Err(format!(
            "--name must be the repository name (`fs-...`, lowercase), found {name:?}"
        ));
    }
    // the title placeholder of the example: when the example changes and the name is not there, that is an error, never a silently wrong title
    if !RELEASE.contains("name: fs-components") {
        return Err("examples/callers/library-release.yml has no `name: fs-components` line to put the repository name into".into());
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
    /// The kind of repo: `library` (callers only: libraries and format packages) or `module` (also a minimal Cargo workspace with one crate and the first CHANGELOG section) or `program` (a repo of descriptions without Rust: the check and Windows callers and `.fs/release.toml` only, NO release caller until the release reads `program.toml`; its check and Windows runs stay red until the hand-written description files exist) or `sheet` (a data-mode sheet module: commands.toml stub, metainfo.xml, CHANGELOG, licences; NO Cargo anywhere; release caller `kind: module`).
    #[arg(long, default_value = "library")]
    kind: String,
    /// `module`: the name of its crate (default: `fs-module-tasks` carries `fs-tasks`); `sheet`: the host name of the module (default: `fs-module-game` is `game`).
    #[arg(long = "crate")]
    krate: Option<String>,
    /// The repository name (`fs-format-okf`), put into the release title.
    #[arg(long)]
    name: String,
    /// The full sha of a reviewed state of fs-tool-release main (never a branch name).
    #[arg(long = "ref")]
    reference: String,
    /// Also make the checkout a NEW git repo: `main` at a first commit (README, CHECKLIST), everything else on the branch `unreviewed/first-landing`, committed and ready to push (nothing is pushed).
    #[arg(long)]
    git: bool,
}

impl RepoInitArgs {
    /// The same arguments for another kind (`library` or `module`).
    pub fn set_kind(&mut self, kind: &str) {
        self.kind = kind.into();
    }

    /// The same arguments with `--git` (a new repo with `main` and the first branch).
    pub fn set_git(&mut self) {
        self.git = true;
    }

    /// The arguments of a run into `dir` (the tests build them without a command line).
    #[must_use]
    pub fn for_test(dir: &Path, name: &str, reference: &str) -> Self {
        Self {
            dir: dir.to_path_buf(),
            kind: "library".into(),
            krate: None,
            name: name.into(),
            reference: reference.into(),
            git: false,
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
    let mut list: Vec<(String, String)> = files(&a.name, &a.reference)?
        .into_iter()
        .map(|(p, c)| (p.to_string(), c))
        .collect();
    match a.kind.as_str() {
        "library" => {}
        "module" => {
            let krate = a
                .krate
                .clone()
                .unwrap_or_else(|| crate::repo_init_module::crate_of(&a.name));
            list.extend(crate::repo_init_module::files(&a.name, &krate)?);
        }
        "sheet" => {
            let host = a
                .krate
                .clone()
                .unwrap_or_else(|| crate::repo_init_module::host_name_of(&a.name));
            for item in &mut list {
                if item.0 == ".github/workflows/release.yml" {
                    item.1 = crate::repo_init_module::sheet_release(&item.1, &host, &a.name)?;
                }
            }
            list.extend(crate::repo_init_module::sheet_files(&a.name, &host)?);
        }
        "program" => {
            // a program repo without Rust: the check, Windows and release-profile files only. NO release caller until the data mode of the release reads
            // `program.toml` (today it packages `scaffold.toml` or `packaging/sets.list`, so a tag of a program repo would fail or pack the wrong thing).
            list.retain(|item| item.0 != ".github/workflows/release.yml");
        }
        other => {
            return Err(format!(
                "kind {other:?} is not known (`library`, `module`, `sheet` or `program`)"
            ))
        }
    }
    for (path, _) in &list {
        // a link (also a dangling one) counts as present: nothing is written through it
        if a.dir.join(path).symlink_metadata().is_ok() {
            return Err(format!(
                "{path} exists already: nothing is overwritten, nothing was written"
            ));
        }
    }
    if a.git {
        // after the checks above: a bad name, ref or existing file leaves no half-made repo
        crate::repo_init_git::begin(&a.dir, &a.name)?;
    }
    for (path, content) in &list {
        write(&a.dir.join(path), content)?;
    }
    if a.git {
        crate::repo_init_git::commit_branch(&a.dir, &a.name)?;
    }
    Ok(list.len())
}

fn write(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    fs::write(path, content).map_err(|e| format!("{}: {e}", path.display()))
}
