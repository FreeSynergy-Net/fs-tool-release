//! Helpers of the chain tests: what GitHub would answer for a green release, and a short name for where a run stopped.

use fs_tool_sys::outcome::Outcome;

use std::fs;

use super::{run_json, World, CAT, SLUG};

/// Everything GitHub would answer for a fully green release of the current head.
pub fn all_green(w: &World, sha: &str) {
    w.runs(SLUG, &run_json(sha, &release_rows()));
    w.runs(
        CAT,
        &run_json("@MAIN@", &[(3, "sign", "main", "completed", "success")]),
    );
    w.release_draft();
}

/// `halt <step> <reason>`, `red <step>` or `done`.
pub fn stopped_at(o: &Outcome) -> String {
    match o {
        Outcome::Halt { step, reason, .. } => format!("halt {step} {reason}"),
        Outcome::Red { step, .. } => format!("red {step}"),
        Outcome::Done { .. } => "done".into(),
    }
}

/// The rows of a CI that is green or red in the required runs `check` and `lint` (workflow `lint` is `lint_result`).
pub fn ci_rows(
    conclusion: &str,
    lint: &str,
) -> Vec<(u64, &'static str, &'static str, &'static str, &'static str)> {
    let c: &'static str = Box::leak(conclusion.to_string().into_boxed_str());
    let l: &'static str = Box::leak(lint.to_string().into_boxed_str());
    vec![
        (1, "check", "unreviewed/feat", "completed", c),
        (4, "lint", "unreviewed/feat", "completed", l),
    ]
}

impl World {
    /// Publishes `.fs/preapproved.toml` of the release repo: committed in the checkout `rel` AND pushed to its origin (a bare
    /// repo that stands in for GitHub; the configured origin URL is the real GitHub one, mapped with `insteadOf`).
    pub fn set_preapproved(&self, repos: &[&str], public_ok: &str) {
        self.write_preapproved(repos, &["Org/fs-catalog"], public_ok, true);
    }

    /// Writes and commits the list; pushes it to the origin only when `push` is set (a local-only commit must count for nothing).
    pub fn write_preapproved(
        &self,
        repos: &[&str],
        catalogs: &[&str],
        public_ok: &str,
        push: bool,
    ) {
        let rel = self.root().join("rel");
        if !rel.join(".git").exists() {
            let bare = self.root().join("rel-origin.git");
            super::git(
                &self.root(),
                &[
                    "init",
                    "--quiet",
                    "--bare",
                    "-b",
                    "main",
                    &bare.display().to_string(),
                ],
            );
            super::git(&rel, &["init", "--quiet", "-b", "main"]);
            let url = "https://github.com/FreeSynergy-Net/fs-tool-release.git";
            super::git(&rel, &["remote", "add", "origin", url]);
            super::git(
                &rel,
                &["config", &format!("url.{}.insteadOf", bare.display()), url],
            );
        }
        fs::create_dir_all(rel.join(".fs")).unwrap();
        let q = |l: &[&str]| {
            l.iter()
                .map(|r| format!("\"{r}\""))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let text = format!(
            "repos = [{}]\ncatalog_targets = [{}]\npublic_ok = \"{public_ok}\"\n[verdict-reach]\nrunner = \"public\"\n",
            q(repos),
            q(catalogs)
        );
        fs::write(rel.join(".fs/preapproved.toml"), text).unwrap();
        super::git(&rel, &["add", "."]);
        super::git(
            &rel,
            &["commit", "--quiet", "--allow-empty", "-m", "preapproved"],
        );
        if push {
            super::git(&rel, &["push", "--quiet", "origin", "main"]);
        }
    }

    /// A sequence of answers: each poll takes the next one, the last stays.
    pub fn runs_seq(&self, repo: &str, answers: &[&str]) {
        let dir = self
            .fake()
            .join(format!("runs-{}.json.seq", repo.replace('/', "_")));
        fs::create_dir_all(&dir).unwrap();
        for (i, a) in answers.iter().enumerate() {
            fs::write(dir.join(format!("{i:03}")), a).unwrap();
        }
    }

    pub fn calls(&self) -> String {
        fs::read_to_string(self.fake().join("calls.log")).unwrap_or_default()
    }

    pub fn count(&self, needle: &str) -> usize {
        self.calls().lines().filter(|l| l.contains(needle)).count()
    }

    /// Writes the verdict file (`<verdict> am <sha>`) and, for a JA, leaves the runner's proof for exactly that sha.
    pub fn approve(&self, sha: &str, verdict: &str) {
        fs::write(
            self.root().join("verdict.md"),
            format!("{verdict} am {sha}\nno findings\n"),
        )
        .unwrap();
        if verdict == "JA" {
            fs::write(self.fake().join(format!("proof-{sha}")), "").unwrap();
        }
    }

    /// A verdict somebody typed: the first line is right, the runner left nothing.
    pub fn handwritten(&self, sha: &str) {
        let _ = fs::remove_file(self.fake().join(format!("proof-{sha}")));
        fs::write(
            self.root().join("verdict.md"),
            format!("JA am {sha}\nlooks fine\n"),
        )
        .unwrap();
    }
}

fn release_rows() -> Vec<(u64, &'static str, &'static str, &'static str, &'static str)> {
    let mut rows = ci_rows("success", "success");
    rows.push((2, "release", "v0.0.9", "completed", "success"));
    // The push CI of the base branch at the same commit: `tag` waits for it (22.12.).
    rows.push((5, "check", "main", "completed", "success"));
    rows.push((6, "lint", "main", "completed", "success"));
    rows
}
