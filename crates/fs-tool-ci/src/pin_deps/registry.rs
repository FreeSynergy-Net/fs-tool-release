//! Pattern: Command (the registry switch of one repo: the old crate repository URL becomes the new one in `.cargo/config.toml` and in the source
//! lines of `Cargo.lock`, and every other place that still names the old URL is listed; versions and checksums are never touched).

use std::fs;
use std::path::{Path, PathBuf};

/// The two addresses of one switch: the old git index and the new sparse repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Switch {
    /// The old index URL as written in `.cargo/config.toml` (`https://github.com/<org>/<repo>`, no `registry+`).
    pub old: String,
    /// The new repository URL (`https://host/path`, https only); the sparse source is `sparse+<new>/`.
    pub new: String,
}

/// What one run found.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Switched {
    /// Files whose text changes (or changed).
    pub changed: Vec<PathBuf>,
    /// Places that still name the old URL after the switch: `path:line` and the kind (`patch` for a `[patch."<old>"]` header).
    pub left: Vec<String>,
}

impl Switch {
    /// A switch, or the reason an address is refused (the new one must be a plain https URL; the old one must not be a `registry+` or `sparse+` source).
    ///
    /// # Errors
    /// An address that is empty, has a space, quote or control character, a new address that is not `https://`, or an old one with a source prefix.
    pub fn new(old: &str, new: &str) -> Result<Self, String> {
        let plain = |u: &str| {
            !u.is_empty()
                && !u
                    .chars()
                    .any(|c| c.is_whitespace() || c.is_control() || c == '"' || c == '@')
        };
        if !plain(old) || !plain(new) {
            return Err(
                "an address is empty or has a space, quote, `@` or control character".into(),
            );
        }
        if !new.starts_with("https://") {
            return Err("the new address must start with https://".into());
        }
        if old.starts_with("registry+") || old.starts_with("sparse+") {
            return Err(
                "the old address is the plain URL, without a `registry+` or `sparse+` prefix"
                    .into(),
            );
        }
        Ok(Self {
            old: old.trim_end_matches('/').into(),
            new: new.trim_end_matches('/').into(),
        })
    }

    fn sparse(&self) -> String {
        format!("sparse+{}/", self.new)
    }

    /// The new text of a `.cargo/config.toml`: every quoted old URL becomes the sparse source, except in a `[patch."<old>"]` header (that block is
    /// reported, never rewritten: a patch of the old index has no new address).
    #[must_use]
    pub fn config_text(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        for line in text.split_inclusive('\n') {
            if line.trim_start().starts_with("[patch.") {
                out.push_str(line);
            } else {
                out.push_str(
                    &line
                        .replace(
                            &format!("\"{}\"", self.old),
                            &format!("\"{}\"", self.sparse()),
                        )
                        .replace(
                            &format!("\"{}/\"", self.old),
                            &format!("\"{}\"", self.sparse()),
                        ),
                );
            }
        }
        out
    }

    /// The new text of a `Cargo.lock`: only `source = "registry+<old>"` lines change (versions and checksums stay).
    #[must_use]
    pub fn lock_text(&self, text: &str) -> String {
        let from = format!("source = \"registry+{}\"", self.old);
        text.replace(&from, &format!("source = \"{}\"", self.sparse()))
    }
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        let Ok(kind) = e.file_type() else { continue };
        if kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            if name != "target" && name != ".git" {
                walk(&p, out);
            }
        } else {
            out.push(p);
        }
    }
}

/// Runs the switch over `dir`: writes the new text unless `check`, and lists what still names the old URL.
#[must_use]
pub fn switch_dir(dir: &Path, s: &Switch, check: bool) -> Switched {
    let mut files = Vec::new();
    walk(dir, &mut files);
    files.sort();
    let mut done = Switched::default();
    for f in files {
        let Ok(text) = fs::read_to_string(&f) else {
            continue;
        };
        let rel = f.strip_prefix(dir).unwrap_or(&f).to_path_buf();
        let name = f.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let in_cargo_dir = f
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|n| n == ".cargo");
        let new = match name {
            "config.toml" | "config" if in_cargo_dir => s.config_text(&text),
            "Cargo.lock" => s.lock_text(&text),
            _ => text.clone(),
        };
        if new != text {
            done.changed.push(rel.clone());
            if !check && fs::write(&f, &new).is_err() {
                done.left.push(format!("{}: cannot write", rel.display()));
                continue;
            }
        }
        for (i, line) in new.lines().enumerate() {
            if line.contains(&s.old) {
                let kind = if line.trim_start().starts_with("[patch.") {
                    "patch block"
                } else {
                    "old address"
                };
                done.left
                    .push(format!("{}:{}: {kind}", rel.display(), i + 1));
            }
        }
    }
    done
}
