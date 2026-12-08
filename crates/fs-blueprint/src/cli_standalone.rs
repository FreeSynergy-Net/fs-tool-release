//! Pattern: Facade (the command `fs-blueprint standalone`: check the blueprint, generate the crate `fs-bundle-<name>` into a workspace, or compare it with what is there).

use crate::cli::{print, read_catalog, Options};
use crate::emit::check::compare;
use crate::emit::generate::{generate_with, planned_paths};
use crate::emit::standalone::standalone_emitters;
use crate::emit::write::{write, DirStore};
use crate::emit::Emitter;
use crate::error::{Coded, Report};
use crate::kit::KitCatalog;
use crate::model::Blueprint;
use crate::repo_fs::FsRepo;
use crate::verified::verify;
use std::io::Write;
use std::path::Path;

fn findings(errors: Vec<Coded>) -> Report {
    Report {
        errors,
        warnings: Vec::new(),
    }
}

pub(crate) fn run_standalone(o: &Options, out: &mut dyn Write) -> Result<i32, String> {
    let ([file], Some(target)) = (o.positional.as_slice(), o.out_dir.as_ref()) else {
        return Err(
            "standalone needs: fs-blueprint standalone SCAFFOLD.TOML --out DIR [--drift]".into(),
        );
    };
    let catalog = read_catalog(o.catalog.as_ref())?;
    let file = Path::new(file);
    let text = std::fs::read_to_string(file)
        .map_err(|e| format!("cannot read {}: {e}", file.display()))?;
    let source = file
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut fail = |report: Report| {
        print(&report, o.lang, out);
        Ok(1)
    };
    let bp = match Blueprint::from_toml(&text) {
        Ok(bp) => bp,
        Err(code) => return fail(findings(vec![code])),
    };
    let repo = FsRepo::new(
        source,
        planned_paths(&bp, &catalog as &dyn KitCatalog),
        o.talks.clone(),
    );
    let verified = match verify(&bp, &catalog, &repo, &o.rules) {
        Ok(v) => v,
        Err(report) => return fail(report),
    };
    let list = standalone_emitters();
    let emitters: Vec<&dyn Emitter> = list.iter().map(AsRef::as_ref).collect();
    let artifacts = match generate_with(&verified, &catalog, &emitters) {
        Ok(a) => a,
        Err(code) => return fail(findings(vec![code])),
    };
    if o.drift {
        let paths = artifacts.iter().map(|a| a.path.clone()).collect();
        let report = compare(&artifacts, &FsRepo::new(target, paths, None));
        print(&report, o.lang, out);
        return Ok(i32::from(!report.is_ok()));
    }
    match write(&artifacts, &mut DirStore::new(target)) {
        Ok(outcome) => {
            drop(writeln!(
                out,
                "fs-blueprint: standalone {} (written {}) below {}",
                bp.program.name,
                outcome.written.len(),
                target.display()
            ));
            Ok(0)
        }
        Err(errors) => fail(findings(errors)),
    }
}
