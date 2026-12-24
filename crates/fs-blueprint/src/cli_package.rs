//! Pattern: Facade (the command `fs-blueprint package`: `rpm BAUPLAN` makes the noarch RPM of a program, `bundle BAUPLAN --binary FILE` the RPM of the program with its own binary, `release --key FILE` the package of the dnf source).

use crate::cli::Options;
use crate::cli_package_words::{split, Extra};
use crate::package_module_sheet::{hybrid_module_spec, module_sheet_spec, SheetInput};
use crate::package_msi::{self, Art};
use crate::package_rpm::{
    filesystem_spec, module_spec_with, program_spec, release_spec, ModuleInput,
};
use crate::rpm_spec::RpmSpec;
use std::io::Write;
use std::path::{Path, PathBuf};

fn finish(mut spec: RpmSpec, x: &Extra, o: &Options, out: &mut dyn Write) -> Result<i32, String> {
    if let Some(art) = x.msi {
        return msi_source(art, &spec, x, o, out);
    }
    spec.source_date = x.source_date;
    let dir = o.out_dir.clone().unwrap_or_else(|| PathBuf::from("."));
    let path = x.format().write_into(&spec, &dir)?;
    drop(writeln!(
        out,
        "fs-blueprint: made {} (not signed: signing is the CI)",
        path.display()
    ));
    Ok(0)
}

/// `msi module|data`: the same file list as the RPM, written as a stage folder plus `main.wxs` (candle and light make the MSI).
fn msi_source(
    art: Art,
    spec: &RpmSpec,
    x: &Extra,
    o: &Options,
    out: &mut dyn Write,
) -> Result<i32, String> {
    let inner = if art.inner_from_name() {
        x.name.clone().unwrap_or_default()
    } else {
        spec.name
            .strip_prefix("fs-")
            .unwrap_or(&spec.name)
            .to_string()
    };
    let dir = o.out_dir.clone().ok_or("package msi needs --out DIR")?;
    msi_into(art, &inner, spec, x, &dir, out)?;
    Ok(0)
}

/// The `WiX` source and the stage folder of one package into `dir`; `inner` is the folder name of the package below its kind folder.
fn msi_into(
    art: Art,
    inner: &str,
    spec: &RpmSpec,
    x: &Extra,
    dir: &Path,
    out: &mut dyn Write,
) -> Result<(), String> {
    let files = package_msi::staged(art, inner, spec)?;
    let product = x.product.clone().unwrap_or_else(|| spec.summary.clone());
    let old = crate::msi_upgrade::replaced(art, &spec.name, &spec.obsoletes)?;
    let wxs = package_msi::render(
        art,
        &spec.name,
        inner,
        &product,
        &package_msi::stage_entries(&files),
        &old,
    );
    package_msi::write(dir, &wxs, &files)?;
    drop(writeln!(
        out,
        "fs-blueprint: made {}/main.wxs and {} staged files (UpgradeCode {})",
        dir.display(),
        files.len(),
        package_msi::upgrade_code(art, &spec.name)
    ));
    Ok(())
}

/// `msi app --name N --bin B[,B...] [--assets CARGO_TOML [--assets-root DIR]] --out DIR`: the `wix/main.wxs` that `cargo wix` builds (the binaries come from its build folder).
fn msi_app(x: &Extra, o: &Options, out: &mut dyn Write) -> Result<i32, String> {
    let name = x
        .name
        .as_deref()
        .ok_or("package msi app needs --name (the cargo package)")?;
    if x.bins.is_empty() {
        return Err("package msi app needs at least one --bin".into());
    }
    let product = x.product.clone().unwrap_or_else(|| name.to_string());
    let mut entries = package_msi::app_entries(&x.bins);
    if let Some(toml) = &x.assets {
        let root = x
            .assets_root
            .clone()
            .map_or_else(|| std::env::current_dir().map_err(|e| e.to_string()), Ok)?;
        let found = crate::package_msi_assets::app_assets(toml, &root)?;
        for n in &found.notes {
            drop(writeln!(out, "fs-blueprint: {n}"));
        }
        entries.extend(found.entries);
    }
    let wxs = package_msi::render(Art::App, name, name, &product, &entries, &[]);
    let dir = o.out_dir.clone().ok_or("package msi needs --out DIR")?;
    package_msi::write(&dir, &wxs, &[])?;
    drop(writeln!(
        out,
        "fs-blueprint: made {}/main.wxs (UpgradeCode {})",
        dir.display(),
        package_msi::upgrade_code(Art::App, name)
    ));
    Ok(0)
}

fn rpm(x: &Extra, o: &Options, out: &mut dyn Write) -> Result<i32, String> {
    let (bp, folder) = match crate::cli_frontend::load(o, "rpm", out)? {
        Ok(loaded) => loaded,
        Err(code) => return Ok(code),
    };
    finish(
        program_spec(&bp, &folder, x.starter_min.as_deref(), &x.release)?,
        x,
        o,
        out,
    )
}

/// `bundle BAUPLAN --binary FILE`: the same files as `rpm`, plus the linked binary.
fn bundle(x: &Extra, o: &Options, out: &mut dyn Write) -> Result<i32, String> {
    if x.starter_min.is_some() {
        return Err("package bundle has no --starter-min (the host is linked in)".into());
    }
    let words = (x.binary.as_deref(), x.arch.as_deref(), x.release.as_str());
    match crate::package_bundle::from_words(words, o, out)? {
        Ok(spec) => finish(spec, x, o, out),
        Err(code) => Ok(code),
    }
}

/// `frontend BAUPLAN`: one rpm `fs-frontend-<program>-<id>` per `[[frontend]]`; with `msi` the source of one MSI per frontend (`--out DIR/<package>/main.wxs` + `stage`).
fn frontend(x: &Extra, o: &Options, out: &mut dyn Write) -> Result<i32, String> {
    let (bp, folder) = match crate::cli_frontend::load(o, "frontend", out)? {
        Ok(loaded) => loaded,
        Err(code) => return Ok(code),
    };
    let dir = o.out_dir.clone().unwrap_or_else(|| PathBuf::from("."));
    drop(writeln!(
        out,
        "fs-blueprint: {} frontend packages",
        bp.frontend.len()
    ));
    for f in &bp.frontend {
        let mut spec = crate::package_frontend::frontend_spec(&bp, f, &folder, &x.release)?;
        if let Some(art) = x.msi {
            let sub = o.out_dir.as_ref().ok_or("package msi needs --out DIR")?;
            msi_into(art, &bp.program.name, &spec, x, &sub.join(&spec.name), out)?;
            continue;
        }
        spec.source_date = x.source_date;
        let path = x.format().write_into(&spec, &dir)?;
        drop(writeln!(
            out,
            "fs-blueprint: made {} (not signed: signing is the CI)",
            path.display()
        ));
    }
    Ok(0)
}

fn release(x: &Extra, o: &Options, out: &mut dyn Write) -> Result<i32, String> {
    let key = x
        .key
        .as_ref()
        .ok_or("package release needs --key FILE (the armored PUBLIC key)")?;
    let bytes = std::fs::read(key).map_err(|e| format!("cannot read {}: {e}", key.display()))?;
    let fp = x.fingerprint.as_deref().ok_or(
        "package release needs --fingerprint <40 hex> (the expected fingerprint of the key)",
    )?;
    let version = x.version.as_deref().unwrap_or(env!("CARGO_PKG_VERSION"));
    finish(
        release_spec(&x.pages, &bytes, fp, version, &x.release)?,
        x,
        o,
        out,
    )
}

fn filesystem(x: &Extra, o: &Options, out: &mut dyn Write) -> Result<i32, String> {
    let version = x.version.as_deref().unwrap_or(env!("CARGO_PKG_VERSION"));
    finish(filesystem_spec(version, &x.release), x, o, out)
}

fn module(x: &Extra, o: &Options, out: &mut dyn Write) -> Result<i32, String> {
    let [folder] = o.positional.as_slice() else {
        return Err("package module needs the module folder: fs-blueprint package module FOLDER --name N --pkg-version V --binary FILE [--arch CPU] [--out DIR] [--parents-dir DIR] [--parent FILE]".into());
    };
    let name = x
        .name
        .as_deref()
        .ok_or("package module needs --name (the host module name)")?;
    let version = x
        .version
        .as_deref()
        .ok_or("package module needs --pkg-version")?;
    if let Some(sheet) = crate::module_hybrid::hybrid_folder(Path::new(folder)) {
        let spec = hybrid_module_spec(&sheet, Path::new(folder), x, (name, version))?;
        return finish(spec, x, o, out);
    }
    if x.binary.is_none() && crate::module_sheet::is_sheet(Path::new(folder)) {
        // module data mode: no binary, noarch, commands.json generated here
        let published = x.parents.published(Path::new(folder))?;
        let input = SheetInput {
            name,
            version,
            release: &x.release,
            hybrid: None,
        };
        return finish(
            module_sheet_spec(Path::new(folder), &input, &published)?,
            x,
            o,
            out,
        );
    }
    let binary = x
        .binary
        .as_deref()
        .ok_or("package module needs --binary FILE (the built service)")?;
    let arch = x.arch.as_deref().unwrap_or(std::env::consts::ARCH);
    let input = ModuleInput {
        name,
        version,
        release: &x.release,
        binary,
        arch,
    };
    let published = x.parents.published(Path::new(folder))?;
    finish(
        module_spec_with(Path::new(folder), &input, &published)?,
        x,
        o,
        out,
    )
}

/// `package` (the words AFTER `package`). Exit codes as the other commands: 0 made, 1 the blueprint has findings, 2 wrong words or an error.
///
/// # Errors
/// The words are wrong, a file cannot be read or the package cannot be made.
pub fn run_package(words: &[String], out: &mut dyn Write) -> Result<i32, String> {
    let Some((kind, rest)) = words.split_first() else {
        return Err(
            "package needs a kind: rpm | bundle | frontend | set | release | filesystem | module | msi"
                .into(),
        );
    };
    if kind == "set" {
        return crate::package_set_cli::run(rest, out);
    }
    let (mut kind, mut rest) = (kind, rest);
    let mut msi = None;
    if kind == "msi" {
        let (art, more) = rest
            .split_first()
            .ok_or("package msi needs a kind: app | module | data | frontend | set")?;
        msi = Some(Art::parse(art).ok_or_else(|| {
            format!("unknown msi kind {art} (app | module | data | frontend | set)")
        })?);
        (kind, rest) = (art, more);
        if art == "set" {
            return crate::package_set_cli::run_msi(rest, out);
        }
    }
    let (mut x, rest) = split(rest)?;
    x.msi = msi;
    if x.msi.is_some() && x.deb {
        return Err("--deb and package msi exclude each other".into());
    }
    let o = crate::cli::parse(&rest)?;
    match kind.as_str() {
        "app" if x.msi.is_some() => msi_app(&x, &o, out),
        "data" if x.msi.is_some() => rpm(&x, &o, out),
        "rpm" if x.msi.is_some() => Err("use package msi data BAUPLAN".into()),
        "rpm" => rpm(&x, &o, out),
        "bundle" if x.msi.is_none() => bundle(&x, &o, out),
        "frontend" => frontend(&x, &o, out),
        "release" => release(&x, &o, out),
        "filesystem" => filesystem(&x, &o, out),
        "module" => module(&x, &o, out),
        other => Err(format!(
            "unknown package kind {other} (rpm | bundle | frontend | set | release | filesystem | module | msi)"
        )),
    }
}
