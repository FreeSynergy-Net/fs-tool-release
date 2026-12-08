//! Pattern: Strategy (two emitters of the standalone crate `fs-bundle-<name>`, run by the same `generate_with` as every other output); which modules are linked is the
//! Specification [`needs_package`] of the program RPM, reused.
//!
//! The program author writes data only (`scaffold.toml` + `forms/`); the generated crate is a Composition Root without a type or logic of its own.

use super::artifact::{join, Artifact, Class, Emitter};
use crate::error::Coded;
use crate::kit::{KitCatalog, ModuleSource};
use crate::model::Blueprint;
use crate::package_rpm::{needs_package, version_nums};
use std::fmt::Write;

/// The module that says who "me" is: part of every standalone program and made first (a rule of this road, not of the program).
pub const PERSONS_MODULE: &str = "person";

/// The two emitters of the command `standalone`.
#[must_use]
pub fn standalone_emitters() -> Vec<Box<dyn Emitter>> {
    vec![Box::new(BundleManifest), Box::new(BundleMain)]
}

/// One linked module: where it comes from and the version its tag names.
struct Linked {
    source: ModuleSource,
    version: String,
}

/// `maker`s of the program in their order: `person` first, then the modules that are packages of their own, as the blueprint lists them.
fn linked(bp: &Blueprint, catalog: &dyn KitCatalog) -> Result<Vec<Linked>, Coded> {
    let mut rows: Vec<(&str, String)> = bp
        .module
        .iter()
        .filter(|m| needs_package(&m.kind))
        .map(|m| (m.name.as_str(), m.version.clone()))
        .collect();
    let persons = match rows.iter().position(|(n, _)| *n == PERSONS_MODULE) {
        Some(i) => rows.remove(i),
        // not named by the program: the newest version the catalog lists
        None => (PERSONS_MODULE, newest(catalog, PERSONS_MODULE)?),
    };
    rows.insert(0, persons);
    rows.into_iter()
        .map(|(name, version)| {
            let source = catalog
                .module_source(name)
                .ok_or_else(|| Coded::new("module-not-linkable").with("module", name))?;
            Ok(Linked { source, version })
        })
        .collect()
}

fn newest(catalog: &dyn KitCatalog, name: &str) -> Result<String, Coded> {
    catalog
        .module(name)
        .and_then(|m| m.tags.into_iter().max_by_key(|t| version_nums(t)))
        .ok_or_else(|| Coded::new("module-not-linkable").with("module", name))
}

fn folder(bp: &Blueprint) -> String {
    join(&["crates", &format!("fs-bundle-{}", bp.program.name)])
}

/// A TOML string with its quotes and escapes.
fn quoted(text: &str) -> String {
    toml::Value::String(text.to_string()).to_string()
}

/// `crates/fs-bundle-<name>/Cargo.toml`: the binary `fs-<name>`, the host and one git dependency per linked module.
pub struct BundleManifest;

impl Emitter for BundleManifest {
    fn emit(&self, bp: &Blueprint, catalog: &dyn KitCatalog) -> Result<Vec<Artifact>, Coded> {
        let name = &bp.program.name;
        let host = catalog
            .linked_host()
            .ok_or_else(|| Coded::new("host-unknown"))?;
        let mut text = format!(
            "[package]\nname = \"fs-bundle-{name}\"\ndescription = \"The host and the modules of the {name} program linked into one binary\"\n\
             version.workspace = true\nauthors.workspace = true\nedition.workspace = true\nlicense.workspace = true\nrust-version.workspace = true\npublish = false\n\n\
             [[bin]]\nname = \"fs-{name}\"\npath = \"src/main.rs\"\n\n[dependencies]\n"
        );
        let tag = |version: &str| format!(", tag = {}", quoted(&format!("v{version}")));
        let mut dependency = |krate: &str, repo: &str, tag: String, feature: &str| {
            // a String never fails to be written to
            let _ = writeln!(
                text,
                "{krate} = {{ git = {}{tag}, default-features = false, features = [\"{feature}\"] }}",
                quoted(repo)
            );
        };
        // only the way `linked`: the binary starts no module process
        let host_tag = host.version.as_deref().map(tag).unwrap_or_default();
        dependency(&host.crate_name, &host.repo, host_tag, "linked");
        for m in linked(bp, catalog)? {
            dependency(
                &m.source.crate_name,
                &m.source.repo,
                tag(&m.version),
                "maker",
            );
        }
        let path = join(&[&folder(bp), "Cargo.toml"]);
        Ok(vec![Artifact::new(path, Class::Generated, text)])
    }
}

/// `crates/fs-bundle-<name>/src/main.rs`: the list of `maker()` calls and one call of the host.
pub struct BundleMain;

impl Emitter for BundleMain {
    fn emit(&self, bp: &Blueprint, catalog: &dyn KitCatalog) -> Result<Vec<Artifact>, Coded> {
        let mut makers = String::new();
        for m in linked(bp, catalog)? {
            let _ = writeln!(
                makers,
                "        {}::maker(),",
                m.source.crate_name.replace('-', "_")
            );
        }
        // `rustfmt::skip`: `cargo fmt` would join a short list into one line, which would be drift
        let text = format!(
            "//! The host and the modules of the {} program in one process.\n//!\n\
             //! Pattern: Composition Root (it lists the makers and calls the host once).\n\n\
             #[rustfmt::skip]\nfn main() -> std::process::ExitCode {{\n    fs_starter_host::run_linked(vec![\n{makers}    ])\n}}\n",
            bp.program.name
        );
        let path = join(&[&folder(bp), "src", "main.rs"]);
        Ok(vec![Artifact::new(path, Class::Generated, text)])
    }
}
