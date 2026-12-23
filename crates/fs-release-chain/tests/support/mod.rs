//! Test support: a throw-away world (local bare remotes instead of GitHub, a fake `gh` and `gpg` first in PATH, a virtual clock).

#![allow(dead_code)]

pub mod flow;
pub mod runs;
pub use runs::run_json;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fs_release_chain::ctx::Target;
use fs_release_chain::sys::{FakeClock, SystemRunner};
use tempfile::TempDir;

pub const SLUG: &str = "Org/fs-demo";
pub const CAT: &str = "Org/fs-catalog";
const GH: &str = include_str!("fake-gh.sh");

pub struct World {
    pub tmp: TempDir,
    pub clock: FakeClock,
}

pub fn git(dir: &Path, args: &[&str]) -> String {
    let o = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .envs(ident())
        .output()
        .expect("git");
    assert!(
        o.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

fn ident() -> Vec<(&'static str, &'static str)> {
    vec![
        ("GIT_AUTHOR_NAME", "t"),
        ("GIT_AUTHOR_EMAIL", "t@e"),
        ("GIT_COMMITTER_NAME", "t"),
        ("GIT_COMMITTER_EMAIL", "t@e"),
    ]
}

/// Makes a fake program executable (the fakes are shell scripts: they only run where there is a shell).
#[cfg(unix)]
pub fn executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// No permission bits here: the fakes need a shell and these tests do not run.
#[cfg(not(unix))]
pub fn executable(_path: &Path) {}

fn script(path: &Path, body: &str) {
    fs::write(path, body).unwrap();
    executable(path);
}

impl World {
    pub fn new() -> World {
        let w = World {
            tmp: TempDir::new().unwrap(),
            clock: FakeClock::default(),
        };
        let (r, d) = (w.root(), w.fake());
        fs::create_dir_all(&d).unwrap();
        fs::create_dir_all(r.join("bin")).unwrap();
        script(&r.join("bin/gh"), GH);
        script(
            &r.join("bin/fs-release"),
            include_str!("fake-fs-release.sh"),
        );
        script(&r.join("bin/gpg"), include_str!("fake-gpg.sh"));
        script(&r.join("bin/fs-packages"), "#!/usr/bin/env bash\necho \"fs-packages $*\" >> \"$FAKE_DIR/calls.log\"\n[ -f \"$FAKE_DIR/store-red\" ] && { echo 'error: catalog not readable' >&2; exit 1; }\nexit 0\n");
        w.program_repo();
        w.catalog_repo();
        w.release_dir();
        w.set_preapproved(&["Org/fs-demo"], "test-ok");
        w.set_gates(true);
        w
    }

    pub fn root(&self) -> PathBuf {
        self.tmp.path().to_path_buf()
    }

    pub fn fake(&self) -> PathBuf {
        self.root().join("fake")
    }

    pub fn work(&self) -> PathBuf {
        self.root().join("work")
    }

    pub fn origin(&self) -> PathBuf {
        self.root().join("origin.git")
    }

    pub fn cat_origin(&self) -> PathBuf {
        self.root().join("cat-origin.git")
    }

    fn init_pair(&self, bare: &Path, clone: &Path, files: &[(&str, &str)]) {
        let r = self.root();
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
        git(
            &r,
            &[
                "clone",
                "--quiet",
                &bare.display().to_string(),
                &clone.display().to_string(),
            ],
        );
        git(clone, &["checkout", "--quiet", "-B", "main"]);
        for (n, c) in files {
            fs::write(clone.join(n), c).unwrap();
        }
        git(clone, &["add", "."]);
        git(clone, &["commit", "--quiet", "-m", "base"]);
        git(clone, &["push", "--quiet", "origin", "main"]);
    }

    fn program_repo(&self) {
        self.init_pair(&self.origin(), &self.work(), &[("README", "demo\n")]);
        git(
            &self.work(),
            &["checkout", "--quiet", "-b", "unreviewed/feat"],
        );
        fs::write(self.work().join("feature"), "x\n").unwrap();
        fs::create_dir_all(self.work().join(".fs")).unwrap();
        fs::write(
            self.work().join(".fs/release.toml"),
            "required = [\"check\", \"lint\"]\n",
        )
        .unwrap();
        git(&self.work(), &["add", "."]);
        git(&self.work(), &["commit", "--quiet", "-m", "feature"]);
    }

    fn catalog_repo(&self) {
        let pk = format!(
            "# catalog\n[[package]]\nid = \"fs-demo\"\nrepo = \"{SLUG}\"\ntag = \"v0.0.1\"\n"
        );
        let xml = format!("<releases><release version=\"0.0.9\"><location>https://x/{SLUG}/releases/download/v0.0.9/a</location></release></releases>\n");
        let xml = xml.replace("Org/fs-demo", "fs-demo");
        self.init_pair(
            &self.cat_origin(),
            &self.root().join("catalog"),
            &[
                ("packages.toml", &pk),
                ("catalog.xml", &xml),
                ("catalog.xml.asc", "SIG-OK"),
            ],
        );
        let (cat, url) = (
            self.root().join("catalog"),
            "https://github.com/Org/fs-catalog.git",
        );
        git(&cat, &["config", "remote.origin.url", url]);
        git(
            &cat,
            &[
                "config",
                &format!("url.{}.insteadOf", self.cat_origin().display()),
                url,
            ],
        );
    }

    fn release_dir(&self) {
        let dir = self.root().join("rel");
        fs::create_dir_all(dir.join("scripts")).unwrap();
        let real = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts");
        fs::copy(
            real.join("check_blinc_lock.py"),
            dir.join("scripts/check_blinc_lock.py"),
        )
        .unwrap();
        fs::write(
            dir.join("scripts/blinc-approved.txt"),
            "# nothing approved\n",
        )
        .unwrap();
        fs::write(dir.join("release-signing-key.asc"), "KEY\n").unwrap();
        script(&dir.join("scripts/gates.sh"), "#!/usr/bin/env bash\necho gates-ran >> \"$FAKE_DIR/gates.log\"\n[ -f \"$FAKE_DIR/gates-red\" ] && { echo 'error: clippy found 1 problem' >&2; exit 1; }\nexit 0\n");
    }

    pub fn set_gates(&self, green: bool) {
        let f = self.fake().join("gates-red");
        if green {
            let _ = fs::remove_file(f);
        } else {
            fs::write(f, "").unwrap();
        }
    }

    pub fn head(&self) -> String {
        git(&self.work(), &["rev-parse", "HEAD"])
    }

    /// Replaces what `gh run list` answers for `repo` (JSON text; `@MAIN@` becomes the main sha of the catalog remote).
    pub fn runs(&self, repo: &str, json: &str) {
        fs::write(
            self.fake()
                .join(format!("runs-{}.json", repo.replace('/', "_"))),
            json,
        )
        .unwrap();
    }

    pub fn release_draft(&self) {
        fs::write(
            self.fake().join("release-Org_fs-demo-v0.0.9.json"),
            "{\"isDraft\":true,\"isPrerelease\":false}",
        )
        .unwrap();
    }

    pub fn target(&self) -> Target {
        Target {
            repo_dir: self.work(),
            slug: SLUG.into(),
            branch: "unreviewed/feat".into(),
            base: "main".into(),
            version: "0.0.9".into(),
            release_dir: self.root().join("rel"),
            catalog_dir: Some(self.root().join("catalog")),
            catalog_slug: CAT.into(),
            verdict: Some(self.root().join("verdict.md")),
            run_id: Some("run1".into()),
            runner_dir: self.root().join("runner"),
            head: None,
            first_chain_ok: true,
            now_secs: fs_release_chain::origin::parse_date("2026-11-12").unwrap() * 86_400 + 3_600,
            audit_log: self.root().join("audit/AUDIT.log"),
            fake: false,
            state_dir: self.root().join("state"),
            prerelease: true,
            wrapper: vec![],
            krate: None,
        }
    }

    pub fn runner(&self) -> SystemRunner {
        let path = format!(
            "{}:{}",
            self.root().join("bin").display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let mut env: Vec<(String, String)> = ident()
            .into_iter()
            .map(|(k, v)| (k.into(), v.into()))
            .collect();
        env.extend([
            ("PATH".into(), path),
            ("FAKE_DIR".into(), self.fake().display().to_string()),
            (
                "FAKE_CAT_ORIGIN".into(),
                self.cat_origin().display().to_string(),
            ),
            ("GIT_CONFIG_GLOBAL".into(), "/dev/null".into()),
            ("GIT_CONFIG_NOSYSTEM".into(), "1".into()),
        ]);
        SystemRunner { env }
    }
}
