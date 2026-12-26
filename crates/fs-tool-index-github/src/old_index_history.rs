//! Pattern: Adapter (the history of the old index `fs-crates` as the generator's `OldIndexHistory`: every question is one `git` call with a FIXED argument list,
//! commits are checked as 40 lowercase hex BEFORE they reach git, so no argument can be an option, a ref name or a path; a git answer other than the two
//! expected ones is an error, never a guess).

use std::path::{Path, PathBuf};
use std::process::Command;

use fs_tool_index_generator::{path_of, OldIndexHistory, Row};

/// The old index checkout (a full clone: a shallow one cannot answer the ancestry question and fails closed).
#[derive(Clone, Debug)]
pub struct GitOldIndex {
    git: PathBuf,
    dir: PathBuf,
}

fn plain_commit(commit: &str) -> Result<(), String> {
    if commit.len() == 40
        && commit
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        Ok(())
    } else {
        Err(format!(
            "{commit:?} is not a commit of 40 lowercase hex digits"
        ))
    }
}

impl GitOldIndex {
    /// The history in `dir`, asked with the `git` at `git` (an absolute path).
    #[must_use]
    pub fn new(git: &Path, dir: &Path) -> Self {
        Self {
            git: git.to_path_buf(),
            dir: dir.to_path_buf(),
        }
    }

    fn run(&self, args: &[&str]) -> Result<std::process::Output, String> {
        Command::new(&self.git)
            .arg("-C")
            .arg(&self.dir)
            .args(args)
            .output()
            .map_err(|e| format!("git: {e}"))
    }

    /// The commit exists in this checkout and is a commit (not a tag object or a tree).
    fn require_commit(&self, commit: &str) -> Result<(), String> {
        plain_commit(commit)?;
        let spec = format!("{commit}^{{commit}}");
        let out = self.run(&[
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            &spec,
        ])?;
        if out.status.success() {
            Ok(())
        } else {
            Err(format!("the old index has no commit {commit}"))
        }
    }
}

impl GitOldIndex {
    /// The bytes of the file `path` (a repo path such as `crates/<name>/<name>-<version>.crate`) in the tree of `commit`, `None` when the commit has no such file;
    /// more than `max` bytes is an error (the cap of a crate file).
    ///
    /// # Errors
    /// The commit is not a plain commit of this checkout, git failed, or the file is longer than `max`.
    pub fn blob_at(&self, commit: &str, path: &str, max: u64) -> Result<Option<Vec<u8>>, String> {
        self.require_commit(commit)?;
        let listed = self.run(&["ls-tree", "-z", "--name-only", commit, "--", path])?;
        if !listed.status.success() {
            return Err(format!(
                "git ls-tree failed: {}",
                String::from_utf8_lossy(&listed.stderr).trim()
            ));
        }
        if listed.stdout.is_empty() {
            return Ok(None);
        }
        let spec = format!("{commit}:{path}");
        let shown = self.run(&["show", "--end-of-options", &spec])?;
        if !shown.status.success() {
            return Err(format!(
                "git show failed: {}",
                String::from_utf8_lossy(&shown.stderr).trim()
            ));
        }
        if shown.stdout.len() as u64 > max {
            return Err(format!("{path} at {commit} is longer than {max} bytes"));
        }
        Ok(Some(shown.stdout))
    }
}

impl OldIndexHistory for GitOldIndex {
    fn cksum_at(&self, commit: &str, name: &str, version: &str) -> Result<Option<String>, String> {
        self.require_commit(commit)?;
        let path = path_of(name);
        // Is the file there at all? `ls-tree` answers 0 with nothing for an absent path and fails for a real problem.
        let listed = self.run(&["ls-tree", "-z", "--name-only", commit, "--", &path])?;
        if !listed.status.success() {
            return Err(format!(
                "git ls-tree failed: {}",
                String::from_utf8_lossy(&listed.stderr).trim()
            ));
        }
        if listed.stdout.is_empty() {
            return Ok(None);
        }
        let spec = format!("{commit}:{path}");
        let shown = self.run(&["show", "--end-of-options", &spec])?;
        if !shown.status.success() {
            return Err(format!(
                "git show failed: {}",
                String::from_utf8_lossy(&shown.stderr).trim()
            ));
        }
        let text = String::from_utf8_lossy(&shown.stdout);
        let mut found = None;
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            let row = Row::from_line(line)
                .ok_or_else(|| format!("{path} at {commit}: not a version line"))?;
            if row.name == name && row.vers == version {
                if found.is_some() {
                    return Err(format!("{name} {version} stands twice at {commit}"));
                }
                found = Some(row.cksum);
            }
        }
        Ok(found)
    }

    fn is_ancestor(&self, ancestor: &str, descendant: &str) -> Result<bool, String> {
        self.require_commit(ancestor)?;
        self.require_commit(descendant)?;
        let out = self.run(&["merge-base", "--is-ancestor", ancestor, descendant])?;
        match out.status.code() {
            Some(0) => Ok(true),
            Some(1) => Ok(false),
            _ => Err(format!(
                "git merge-base failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            )),
        }
    }
}
