//! Pattern: Proxy - a stand-in for the registry that also holds the crates already planned in this run, so that a later unit can be packaged against them.
//!
//! It is a throw-away clone of the registry checkout inside the work directory, filled with the SAME `publish` (same guards) and the SAME `.crate` files that
//! `apply` gets. Cargo sees it by source replacement (`<work-dir>/.cargo/config.toml`), only while a unit that needs it is packaged and checked; the crate
//! metadata and the lock keep the real registry URL. The real registry is never written here, and `apply` knows nothing of it.

use std::fmt::Write as _;
use std::path::PathBuf;

use anyhow::{Context, Result};

use super::ScanArgs;
use crate::publish::{git, git_out, publish, PublishArgs};

/// The staged registry of one scan; created on first use.
#[derive(Default)]
pub(super) struct Staging {
    /// Plan lines already entered into the staged registry.
    done: usize,
}

/// While this lives, cargo below the work directory reads the staged registry.
pub(super) struct Replaced(PathBuf);

impl Drop for Replaced {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

impl Staging {
    /// Enters the new plan lines into the staged registry and points cargo at it for the registries `urls`.
    pub(super) fn offer(&mut self, a: &ScanArgs, plan: &str, urls: &[String]) -> Result<Replaced> {
        let dir = std::path::absolute(a.work_dir.join("staged-registry"))?;
        let url = format!("file://{}", dir.display());
        if !dir.exists() {
            create(a, &dir, &url)?;
        }
        let index_url = urls.first().context("no registry to stand in for")?;
        for line in plan.lines().skip(self.done) {
            let f: Vec<&str> = line.split('\t').collect();
            let (tag, file) = (f[1], f[6]);
            publish(&PublishArgs {
                git_ref: format!("refs/tags/{tag}"),
                crate_file: a.out.join(file),
                registry_dir: dir.clone(),
                index_url: index_url.clone(),
                upload: "crates/{crate}".into(),
                source: String::new(),
            })
            .with_context(|| format!("staging `{file}`"))?;
            self.done += 1;
        }
        let quoted = |s: &str| toml::Value::String(s.to_string()).to_string();
        let mut config = format!("[source.fs-staged]\nregistry = {}\n", quoted(&url));
        for (n, real) in urls.iter().enumerate() {
            let _ = write!(
                config,
                "[source.fs-real-{n}]\nregistry = {}\nreplace-with = \"fs-staged\"\n",
                quoted(real)
            );
        }
        let cargo = a.work_dir.join(".cargo");
        std::fs::create_dir_all(&cargo)?;
        std::fs::write(cargo.join("config.toml"), config)?;
        Ok(Replaced(cargo.join("config.toml")))
    }
}

/// Clones the registry checkout and lets `dl` of the clone point at the clone.
fn create(a: &ScanArgs, dir: &std::path::Path, url: &str) -> Result<()> {
    let from = std::path::absolute(&a.registry_dir)?;
    git_out(
        &a.work_dir,
        &[
            "clone",
            "-q",
            &from.to_string_lossy(),
            &dir.to_string_lossy(),
        ],
    )?;
    // job 1 has no git identity; this one only ever commits into the throw-away clone
    git(dir, &["config", "user.name", "fs-crate-index staging"])?;
    git(dir, &["config", "user.email", "staging@localhost"])?;
    let config =
        serde_json::json!({ "dl": format!("{url}/crates/{{crate}}/{{crate}}-{{version}}.crate") });
    std::fs::write(dir.join("config.json"), config.to_string())?;
    git(dir, &["commit", "-q", "-m", "staging", "config.json"])
}
