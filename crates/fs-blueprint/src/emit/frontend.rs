//! Pattern: Strategy (the emitter of `[[frontend]]`, one manifest per frontend, ADR 0099 point 12: no frontend crate, only the frontend manifest and the package `layout` that carries the exchange file).
//!
//! The manifest is an `AppStream` addon of the program (`fs:exec = fs-forms-run`, `fs:frontend-id`, `fs:covers`, `fs:contract`; ADR 0094); the package `layout` is a
//! small data file that names the exchange file of the forms description and what it covers. Both are plain data: nothing here is code.

use super::artifact::{Artifact, Class, Emitter};
use super::slot::{Slot, Values};
use crate::error::Coded;
use crate::kit::KitCatalog;
use crate::model::{Blueprint, Covers, Frontend as ModelFrontend};
use serde::Serialize;

/// The program that runs every forms description: the frontend is data, this is its host.
pub const HOST: &str = "fs-forms-run";

/// The format of the package `layout` file. 1 was the first, unnumbered shape under a Cargo-shaped `[package]` table; 2 is the `[layout]` table with a `format` key.
/// A reader takes 2, and takes 1 (a `[package]` table) for one release with a visible note; the old shape goes in the next release.
pub const LAYOUT_FORMAT: u32 = 2;

/// Text for an XML element or attribute value.
fn xml(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
    out
}

/// The cover of a frontend as one word: `all`, or the entries separated by commas.
fn covers(c: &Covers) -> String {
    match c {
        Covers::Word(w) => w.clone(),
        Covers::List(l) => l.join(","),
    }
}

/// The licence of the manifest data itself (`AppStream` requires `metadata_license` of every component).
const METADATA_LICENSE: &str = "CC0-1.0";

/// The id of the frontend: the standard of the frontend (`board`), equal to the id in its forms file and to the file name `<id>.metainfo.xml` the starter looks for.
#[must_use]
pub fn frontend_id(f: &ModelFrontend) -> String {
    f.standard.clone()
}

/// The text of the manifest of one frontend (an `AppStream` addon of the program; `requires` names the program component and its version, F4 of the review).
///
/// # Errors
/// A code when a slot of the blueprint cannot be filled.
pub fn manifest_text(bp: &Blueprint, f: &ModelFrontend) -> Result<String, Coded> {
    let values = Values::of(bp)?;
    Ok(manifest_body(f, &values))
}

fn manifest_body(f: &ModelFrontend, values: &Values) -> String {
    let id = frontend_id(f);
    let app = values.get(Slot::AppId);
    format!(
        "<component type=\"addon\">\n  <id>{app}.{standard}</id>\n  <metadata_license>{METADATA_LICENSE}</metadata_license>\n  <extends>{app}</extends>\n  <name>{name} {standard}</name>\n  <summary>{summary}</summary>\n  \
         <requires>\n    <id version=\"{version}\" compare=\"ge\">{app}</id>\n  </requires>\n  <custom>\n    <value key=\"fs:frontend-id\">{id}</value>\n    \
         <value key=\"fs:exec\">{HOST}</value>\n    <value key=\"fs:layout\">{layout}</value>\n    <value key=\"fs:covers\">{covers}</value>\n    \
         <value key=\"fs:contract\">{contract}</value>\n    <value key=\"fs:contract-id\">{contract_id}</value>\n  </custom>\n</component>\n",
        app = xml(app),
        standard = xml(&f.standard),
        name = xml(values.get(Slot::Pascal)),
        summary = xml(values.get(Slot::SummaryEn)),
        contract = xml(values.get(Slot::ContractVersion)),
        version = xml(values.get(Slot::Version)),
        contract_id = xml(values.get(Slot::ContractId)),
        id = xml(&id),
        layout = xml(&f.layout),
        covers = xml(&covers(&f.covers)),
    )
}

fn manifest(f: &ModelFrontend, values: &Values) -> Artifact {
    Artifact::new(
        format!("packaging/frontends/{}.metainfo.xml", frontend_id(f)),
        Class::Generated,
        manifest_body(f, values),
    )
}

/// The package `layout`: its name, the program and version it belongs to, and one exchange file per frontend with what that file covers.
fn layout_package(bp: &Blueprint, values: &Values) -> Result<Artifact, Coded> {
    let name = format!("{}-layout", values.get(Slot::Kebab));
    let package = LayoutPackage {
        layout: LayoutHead {
            format: LAYOUT_FORMAT,
            name: &name,
            program: values.get(Slot::Program),
            version: values.get(Slot::Version),
            host: HOST,
        },
        file: bp
            .frontend
            .iter()
            .map(|f| ExchangeFile {
                role: "exchange",
                frontend: &f.standard,
                path: &f.layout,
                covers: covers(&f.covers),
            })
            .collect(),
    };
    // the writer of the toml crate escapes every value: a quote or a backslash in a path cannot break the file
    let body = toml::to_string(&package).map_err(|_| Coded::new("blueprint-unserializable"))?;
    Ok(Artifact::new(
        format!("packaging/layout/{name}.toml"),
        Class::Generated,
        body,
    ))
}

#[derive(Serialize)]
struct LayoutHead<'a> {
    format: u32,
    name: &'a str,
    program: &'a str,
    version: &'a str,
    host: &'a str,
}

#[derive(Serialize)]
struct ExchangeFile<'a> {
    role: &'a str,
    frontend: &'a str,
    path: &'a str,
    covers: String,
}

/// The package `layout` as it is written (the order of the fields is the order of the file).
#[derive(Serialize)]
struct LayoutPackage<'a> {
    layout: LayoutHead<'a>,
    file: Vec<ExchangeFile<'a>>,
}

/// The frontends of the program as data: one manifest each and the package `layout`.
pub struct Frontend;

impl Emitter for Frontend {
    fn emit(&self, bp: &Blueprint, _: &dyn KitCatalog) -> Result<Vec<Artifact>, Coded> {
        let values = Values::of(bp)?;
        let mut out: Vec<Artifact> = bp.frontend.iter().map(|f| manifest(f, &values)).collect();
        out.push(layout_package(bp, &values)?);
        Ok(out)
    }
}
