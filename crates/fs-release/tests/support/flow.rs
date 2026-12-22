//! Test support for the flow: release checkout with the pre-approved list, bare remote of the program, approvals, targets.

use std::fs;

use fs_release_chain::ctx::Target;
use fs_release_chain::origin::parse_date;
use fs_release_chain::sys::SystemRunner;

use super::{git, World};

pub const SLUG: &str = "Org/demo";

impl World {
    pub fn remote(&self) -> std::path::PathBuf {
        self.root().join("demo-origin.git")
    }

    /// `origin` of the program and of the release checkout: GitHub URLs that git rewrites to local bare repos.
    pub fn flow_setup(&self, public_ok: &str) {
        let r = self.root();
        git(
            &r,
            &[
                "init",
                "--quiet",
                "--bare",
                "-b",
                "main",
                &self.remote().display().to_string(),
            ],
        );
        let w = self.work();
        let url = "https://github.com/Org/demo.git";
        git(&w, &["config", "remote.origin.url", url]);
        git(
            &w,
            &[
                "config",
                &format!("url.{}.insteadOf", self.remote().display()),
                url,
            ],
        );
        git(&w, &["push", "--quiet", "origin", "main"]);
        // The release checkout: a repo whose origin is FreeSynergy-Net/fs-tool-release, with the list on origin/main.
        let bare = r.join("rel-origin.git");
        git(
            &r,
            &[
                "init",
                "--quiet",
                "--bare",
                "-b",
                "main",
                &bare.display().to_string(),
            ],
        );
        let rel = self.rel();
        git(&rel, &["init", "--quiet", "-b", "main"]);
        fs::create_dir_all(rel.join(".fs")).unwrap();
        fs::write(
            rel.join(".fs/preapproved.toml"),
            format!("repos = [\"{SLUG}\"]\ncatalog_targets = [\"FreeSynergy/Catalog\"]\npublic_ok = \"{public_ok}\"\n[verdict-reach]\nrunner = \"public\"\n"),
        )
        .unwrap();
        git(&rel, &["add", ".fs"]);
        git(&rel, &["commit", "--quiet", "-m", "list"]);
        let rurl = "https://github.com/FreeSynergy-Net/fs-tool-release.git";
        git(&rel, &["remote", "add", "origin", rurl]);
        git(
            &rel,
            &["config", &format!("url.{}.insteadOf", bare.display()), rurl],
        );
        git(&rel, &["push", "--quiet", "origin", "main"]);
    }

    pub fn target(&self) -> Target {
        let today = parse_date("2026-11-12").unwrap();
        Target {
            repo_dir: self.work(),
            slug: SLUG.into(),
            branch: "feat".into(),
            base: "main".into(),
            version: "0.0.9".into(),
            release_dir: self.rel(),
            catalog_dir: None,
            catalog_slug: "FreeSynergy-Net/Catalog".into(),
            verdict: Some(self.root().join("verdict.md")),
            run_id: Some("run1".into()),
            runner_dir: self.root().join("runner"),
            head: None,
            first_chain_ok: true,
            now_secs: today * 86_400 + 3_600,
            audit_log: self.root().join("audit/AUDIT.log"),
            fake: false,
            state_dir: self.root().join("state"),
            prerelease: true,
            wrapper: vec![],
            krate: None,
        }
    }

    #[allow(clippy::unused_self)] // kept as a method: every test asks the world for its runner
    pub fn runner(&self) -> SystemRunner {
        let mut env: Vec<(String, String)> = super::ident()
            .into_iter()
            .map(|(k, v)| (k.into(), v.into()))
            .collect();
        env.push(("GIT_CONFIG_GLOBAL".into(), "/dev/null".into()));
        env.push(("GIT_CONFIG_NOSYSTEM".into(), "1".into()));
        let bin = self.root().join("bin");
        fs::create_dir_all(&bin).unwrap();
        let fake = bin.join("fs-release");
        fs::write(
            &fake,
            include_str!("../../../fs-release-chain/tests/support/fake-fs-release.sh"),
        )
        .unwrap();
        fs::set_permissions(&fake, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        env.push((
            "PATH".into(),
            format!(
                "{}:{}",
                bin.display(),
                std::env::var("PATH").unwrap_or_default()
            ),
        ));
        env.push((
            "FAKE_DIR".into(),
            self.root().join("fake").display().to_string(),
        ));
        SystemRunner { env }
    }

    /// Writes the verdict file (`<verdict> am <sha>`) and, for a JA, leaves the runner's proof for exactly that sha
    /// (the fake `fs-release check-approval` in `PATH` answers green only then).
    pub fn approve(&self, sha: &str, verdict: &str) {
        let fake = self.root().join("fake");
        fs::create_dir_all(&fake).unwrap();
        fs::write(
            self.root().join("verdict.md"),
            format!("{verdict} am {sha}\nno findings\n"),
        )
        .unwrap();
        if verdict == "JA" {
            fs::write(fake.join(format!("proof-{sha}")), "").unwrap();
        }
    }

    /// Takes the approval of this head away (verdict file and proof).
    pub fn revoke(&self, sha: &str) {
        let _ = fs::remove_file(self.root().join("verdict.md"));
        let _ = fs::remove_file(self.root().join(format!("fake/proof-{sha}")));
    }

    pub fn audit(&self) -> String {
        fs::read_to_string(self.root().join("audit/AUDIT.log")).unwrap_or_default()
    }

    pub fn remote_has(&self, name: &str) -> bool {
        let o = std::process::Command::new("git")
            .args([
                "--git-dir",
                &self.remote().display().to_string(),
                "rev-parse",
                "--verify",
                "--quiet",
                name,
            ])
            .output()
            .unwrap();
        o.status.success()
    }
}
