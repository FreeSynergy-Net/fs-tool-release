//! Pattern: Facade (the command `fs-blueprint new`: check the blueprint, generate the program, write it; on an error nothing is written).

use crate::cli::{print, read_catalog, Options};
use crate::emit::generate;
use crate::emit::generate::planned_paths;
use crate::emit::layout::is_toml;
use crate::emit::write::{write, DirStore};
use crate::emit::Class;
use crate::error::Report;
use crate::kit::{KitCatalog, RepoView};
use crate::model::Blueprint;
use crate::repo_fs::FsRepo;
use crate::verified::verify;
use std::io::Write;
use std::path::{Path, PathBuf};

/// A file of the blueprint's folder, the place it goes to in the program folder, and the text to write instead of the file (the manifest with its `[ci] release`).
type Place = (PathBuf, PathBuf, Option<String>);

/// Every file that goes with the blueprint (the blueprint itself and the files below `forms/`), no links, in a fixed order.
fn list_places(file: &Path, manifest: &str, source: &Path, target: &Path) -> Vec<Place> {
    fn tree(from: &Path, to: &Path, out: &mut Vec<Place>) {
        let Ok(entries) = std::fs::read_dir(from) else {
            return;
        };
        let mut list: Vec<_> = entries.flatten().collect();
        list.sort_by_key(std::fs::DirEntry::file_name);
        for e in list {
            let Ok(meta) = std::fs::symlink_metadata(e.path()) else {
                continue;
            };
            let to = to.join(e.file_name());
            if meta.is_dir() {
                tree(&e.path(), &to, out);
            } else if meta.is_file() {
                out.push((e.path(), to, None));
            }
        }
    }
    let mut out = vec![(
        file.to_path_buf(),
        target.join("scaffold.toml"),
        Some(manifest.to_string()),
    )];
    tree(&source.join("forms"), &target.join("forms"), &mut out);
    out
}

/// Before anything is written: a place that holds another content (or something that cannot be compared) is a conflict, and nothing is overwritten.
fn conflicts(places: &[Place]) -> Result<(), String> {
    for (from, to, over) in places {
        if std::fs::symlink_metadata(to).is_err() {
            continue;
        }
        let want = over
            .as_ref()
            .map_or_else(|| std::fs::read(from), |t| Ok(t.as_bytes().to_vec()));
        let same = match (want, std::fs::read(to)) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        };
        if !same {
            return Err(format!(
                "{} exists and is not the same as {}",
                to.display(),
                from.display()
            ));
        }
    }
    Ok(())
}

/// Puts the files in place (made when missing, left when the same).
fn apply(places: &[Place]) -> Result<(), String> {
    // the same look again: nothing is ever overwritten, whatever the caller did before; at this point the program files are already written
    conflicts(places).map_err(|e| {
        format!("{e}: this file was left as it is, but the program files are already written")
    })?;
    for (from, to, over) in places {
        let bytes = match over {
            Some(t) => t.as_bytes().to_vec(),
            None => {
                std::fs::read(from).map_err(|e| format!("cannot read {}: {e}", from.display()))?
            }
        };
        if std::fs::read(to).is_ok_and(|old| old == bytes) {
            continue;
        }
        if let Some(dir) = to.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        std::fs::write(to, bytes).map_err(|e| format!("cannot write {}: {e}", to.display()))?;
    }
    Ok(())
}

/// The view of the folder of the blueprint, plus the forms description that `new` makes itself (it is there for the check, with nothing to read).
struct WithSeed<'a> {
    repo: &'a FsRepo,
    paths: Vec<&'a str>,
}

impl RepoView for WithSeed<'_> {
    fn exists(&self, path: &str) -> bool {
        (self.paths.contains(&path) && is_toml(path))
            || path == crate::emit::settings::PATH
            || self.repo.exists(path)
    }
    fn covers_generated(&self, path: &str) -> bool {
        self.repo.covers_generated(path)
    }
    fn unowned_files(&self) -> Vec<String> {
        self.repo.unowned_files()
    }
    fn main_files(&self) -> Vec<String> {
        self.repo.main_files()
    }
    fn read(&self, path: &str) -> Option<String> {
        // the empty declaration of the settings that `new` makes itself is there for the check, with nothing to read
        self.repo.read(path).or_else(|| {
            (path == crate::emit::settings::PATH).then(|| crate::emit::settings::EMPTY.to_string())
        })
    }
    fn workflow_files(&self) -> Vec<String> {
        self.repo.workflow_files()
    }
    fn remote_files(&self) -> Option<&dyn crate::remote_file::RemoteFiles> {
        self.repo.remote_files()
    }
    fn talk_exists(&self, path: &str) -> bool {
        self.repo.talk_exists(path)
    }
}

fn same_folder(a: &Path, b: &Path) -> bool {
    matches!((a.canonicalize(), b.canonicalize()), (Ok(x), Ok(y)) if x == y)
}

/// `new` (the words AFTER `new`) with a hook that runs between the look at the conflicts and the first write (a test makes a file appear there: the race the look cannot prevent).
///
/// # Errors
/// The words are wrong, or a file cannot be read, or a place is taken (the text says whether anything was written).
pub fn new_with_hook(
    words: &[String],
    out: &mut dyn Write,
    between: &dyn Fn(),
) -> Result<i32, String> {
    let o = crate::cli::parse(words)?;
    run_new_with(&o, out, between)
}

pub(crate) fn run_new(o: &Options, out: &mut dyn Write) -> Result<i32, String> {
    run_new_with(o, out, &|| {})
}

fn run_new_with(o: &Options, out: &mut dyn Write, between: &dyn Fn()) -> Result<i32, String> {
    let [file] = o.positional.as_slice() else {
        return Err("new needs the blueprint: fs-blueprint new BAUPLAN [--out DIR]".to_string());
    };
    let catalog = read_catalog(o.catalog.as_ref())?;
    let file = Path::new(file);
    let text = std::fs::read_to_string(file)
        .map_err(|e| format!("cannot read {}: {e}", file.display()))?;
    let source = file
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let fail = |report: &Report, out: &mut dyn Write| {
        print(report, o.lang, out);
        Ok(1)
    };
    let mut bp = match Blueprint::from_toml(&text) {
        Ok(bp) => bp,
        Err(code) => {
            return fail(
                &Report {
                    errors: vec![code],
                    warnings: Vec::new(),
                },
                out,
            )
        }
    };
    let target = o
        .out_dir
        .clone()
        .unwrap_or_else(|| format!("fs-{}", bp.program.name).into());
    let in_place = same_folder(source, &target);
    // the fs-release state is a value of the manifest: `new` writes the start value (the known pin, or `--release`) when the manifest has none
    let manifest_text = with_release(&text, &mut bp, o.release.as_deref(), in_place)?;
    let repo = FsRepo::new(
        source,
        planned_paths(&bp, &catalog as &dyn KitCatalog),
        o.talks.clone(),
    );
    // `new` makes the forms description when the author brought none
    let view = WithSeed {
        repo: &repo,
        paths: bp.frontend.iter().map(|f| f.layout.as_str()).collect(),
    };
    let verified = match verify(&bp, &catalog, &view, &o.rules) {
        Ok(v) => v,
        Err(report) => return fail(&report, out),
    };
    let mut artifacts = match generate(&verified, &catalog) {
        Ok(a) => a,
        Err(code) => {
            return fail(
                &Report {
                    errors: vec![code],
                    warnings: Vec::new(),
                },
                out,
            )
        }
    };
    // the forms descriptions of the author are the ones that stay: the seed is only for a program that brought none
    artifacts.retain(|a| {
        !(a.class == Class::Seed
            && bp.frontend.iter().any(|f| f.layout == a.path)
            && source.join(&a.path).is_file())
    });
    // everything that could conflict is looked at BEFORE the first byte is written: on an error the target is as it was
    let places = if in_place {
        Vec::new()
    } else {
        list_places(file, &manifest_text, source, &target)
    };
    conflicts(&places).map_err(|e| format!("{e}: nothing was written"))?;
    between();
    let outcome = match write(&artifacts, &mut DirStore::new(&target)) {
        Ok(outcome) => outcome,
        Err(errors) => {
            return fail(
                &Report {
                    errors,
                    warnings: Vec::new(),
                },
                out,
            )
        }
    };
    apply(&places)?;
    // the full path is named, and a target nobody asked for is called the default: a program never lands in a working tree unnoticed
    let full = std::path::absolute(&target).unwrap_or_else(|_| target.clone());
    let how = if o.out_dir.is_some() {
        ""
    } else {
        " (default target, choose another with --out DIR)"
    };
    drop(writeln!(
        out,
        "fs-blueprint: made {} (written {}, kept {}); a data package, no code; next: commit {}{how}",
        bp.program.name,
        outcome.written.len(),
        outcome.kept.len(),
        full.display()
    ));
    Ok(0)
}

/// The text of the manifest as `new` writes it (in the folder of the manifest itself nothing is written): with `[ci] release` (appended when there is none: the value of `--release`, else the known pin of the tool); `bp` gets the same value, so what is generated and what is written agree.
///
/// # Errors
/// `--release` differs from the `[ci] release` the manifest already has (the manifest is the one source; change it there).
fn with_release(
    text: &str,
    bp: &mut Blueprint,
    want: Option<&str>,
    in_place: bool,
) -> Result<String, String> {
    if in_place && want.is_some() {
        return Err("--release in the folder of the manifest: write [ci] release into the manifest yourself (scripts/set-ci-release <40 hex> <repo-dir>)".to_string());
    }
    if let Some(have) = bp.ci.as_ref().map(|c| c.release.clone()) {
        return match want {
            Some(w) if w != have => Err(format!(
                "--release {w} differs from [ci] release {have} of the manifest; change the manifest"
            )),
            _ => Ok(text.to_string()),
        };
    }
    if in_place {
        // the manifest of the author is never rewritten: without the value the check says `ci-release-missing`
        return Ok(text.to_string());
    }
    let release = want.unwrap_or(crate::emit::skeleton::DEFAULT_RELEASE);
    bp.ci = Some(crate::model::Ci {
        release: release.to_string(),
    });
    let sep = if text.ends_with('\n') { "" } else { "\n" };
    let appended = format!("{text}{sep}\n[ci]\nrelease = \"{release}\"\n");
    // the table goes where the canonical form has it (`fmt --check` stays green on what `new` writes); comments are kept
    let canonical = crate::cli_fmt::canonical(bp).map_err(|c| c.to_string())?;
    Ok(crate::fmt_order::in_order(&appended, &canonical).unwrap_or(appended))
}
