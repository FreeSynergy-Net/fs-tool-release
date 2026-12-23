//! Pattern: Strategy – one object per kind of name; the gate asks each one for its names and never branches on the kind.

use std::fs;
use std::path::{Path, PathBuf};

use super::toml_flow::{names as toml_names, Kind};

use super::flow_kinds::{CaseLabels, ScriptLiterals, Subfields, WithKeys};

/// One name found in a checkout and where it stands (for the message only).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Name {
    pub text: String,
    pub place: String,
}

/// A kind of name the gate checks. Add a kind = add an object to [`all_kinds`].
pub trait NameKind {
    /// Stable label of the kind (first column of the baseline).
    fn label(&self) -> &'static str;
    /// Every name of this kind under `root` (duplicates allowed).
    ///
    /// # Errors
    /// A file cannot be read.
    fn names(&self, root: &Path) -> Result<Vec<Name>, String>;
}

/// The kinds the gate checks.
#[must_use]
pub fn all_kinds() -> Vec<Box<dyn NameKind>> {
    vec![
        Box::new(FileNames),
        Box::new(StepIds),
        Box::new(CallTargets),
        Box::new(InputKeys),
        Box::new(RustIdents),
        Box::new(CaseLabels),
        Box::new(WithKeys),
        Box::new(Subfields),
        Box::new(ScriptLiterals),
    ]
}

/// Paths of all files (relative, `/`-separated).
pub struct FileNames;
/// Step ids of the workflow files: `  - <id>:`.
pub struct StepIds;
/// Targets of `call: <name>:<version>@fs`.
pub struct CallTargets;
/// Keys read as `.input.<key>`.
pub struct InputKeys;
/// Names of Rust items (fn, struct, enum, trait, mod, const, static, type).
pub struct RustIdents;

impl NameKind for FileNames {
    fn label(&self) -> &'static str {
        "file"
    }
    fn names(&self, root: &Path) -> Result<Vec<Name>, String> {
        Ok(files(root, |_| true)?
            .into_iter()
            .map(|(rel, _)| Name {
                text: rel.clone(),
                place: rel,
            })
            .collect())
    }
}

impl NameKind for StepIds {
    fn label(&self) -> &'static str {
        "step"
    }
    fn names(&self, root: &Path) -> Result<Vec<Name>, String> {
        flow_names(root, Kind::Step, |line| {
            let id = line.strip_prefix("  - ")?.split_once(':')?;
            (is_ident(id.0) && id.1.trim().is_empty()).then(|| vec![id.0.to_string()])
        })
    }
}

impl NameKind for CallTargets {
    fn label(&self) -> &'static str {
        "call"
    }
    fn names(&self, root: &Path) -> Result<Vec<Name>, String> {
        flow_names(root, Kind::Call, |line| {
            let v = line.trim_start().strip_prefix("call: ")?;
            let target = v.split(':').next()?;
            is_ident(target).then(|| vec![target.to_string()])
        })
    }
}

impl NameKind for InputKeys {
    fn label(&self) -> &'static str {
        "input"
    }
    fn names(&self, root: &Path) -> Result<Vec<Name>, String> {
        per_line(root, is_workflow, |line| {
            let keys: Vec<String> = line
                .split(".input.")
                .skip(1)
                .map(|r| {
                    r.chars()
                        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                        .collect::<String>()
                })
                .filter(|k| !k.is_empty())
                .collect();
            (!keys.is_empty()).then_some(keys)
        })
    }
}

impl NameKind for RustIdents {
    fn label(&self) -> &'static str {
        "rust"
    }
    fn names(&self, root: &Path) -> Result<Vec<Name>, String> {
        per_line(
            root,
            |p| has_extension(p, "rs"),
            |line| {
                if line.trim_start().starts_with("//") {
                    return None;
                }
                // only the text outside string literals (even segments between `"`)
                let code: Vec<&str> = line.split('"').step_by(2).collect();
                let words: Vec<&str> = code
                    .iter()
                    .flat_map(|seg| seg.split(|c: char| !(c.is_alphanumeric() || c == '_')))
                    .filter(|w| !w.is_empty())
                    .collect();
                let found: Vec<String> = words
                    .windows(2)
                    .filter(|w| ITEM_KEYWORDS.contains(&w[0]))
                    .map(|w| w[1].to_string())
                    .collect();
                (!found.is_empty()).then_some(found)
            },
        )
    }
}

/// The Rust syntax that introduces a named item (the language, not a word list of ours).
const ITEM_KEYWORDS: [&str; 8] = [
    "fn", "struct", "enum", "trait", "mod", "const", "static", "type",
];

pub(super) fn is_workflow(rel: &str) -> bool {
    rel.starts_with("workflows/") && (has_extension(rel, "yaml") || has_extension(rel, "toml"))
}

pub(super) fn has_extension(rel: &str, ext: &str) -> bool {
    Path::new(rel)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(ext))
}

pub(super) fn is_ident(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// The names of one kind in every flow file: a `.toml` flow is read as TOML (fail closed), a `.yaml` flow line by line.
fn flow_names(
    root: &Path,
    kind: Kind,
    yaml_line: impl Fn(&str) -> Option<Vec<String>>,
) -> Result<Vec<Name>, String> {
    let mut out = Vec::new();
    for (rel, path) in files(root, is_workflow)? {
        let text = fs::read_to_string(&path).map_err(|e| format!("{rel}: {e}"))?;
        if has_extension(&rel, "toml") {
            for (place, name) in toml_names(&text, kind).map_err(|e| format!("{rel}: {e}"))? {
                out.push(Name {
                    text: name,
                    place: format!("{rel}:{place}"),
                });
            }
            continue;
        }
        for (i, line) in text.lines().enumerate() {
            for t in yaml_line(line).unwrap_or_default() {
                out.push(Name {
                    text: t,
                    place: format!("{rel}:{}", i + 1),
                });
            }
        }
    }
    Ok(out)
}

fn per_line(
    root: &Path,
    pick: impl Fn(&str) -> bool,
    extract: impl Fn(&str) -> Option<Vec<String>>,
) -> Result<Vec<Name>, String> {
    let mut out = Vec::new();
    for (rel, path) in files(root, pick)? {
        // an unreadable or non-UTF-8 file is an error, never skipped: a skipped file would hide its names
        let text = fs::read_to_string(&path).map_err(|e| format!("{rel}: {e}"))?;
        for (i, line) in text.lines().enumerate() {
            for t in extract(line).unwrap_or_default() {
                out.push(Name {
                    text: t,
                    place: format!("{rel}:{}", i + 1),
                });
            }
        }
    }
    Ok(out)
}

/// All files under `root` (not `.git`, `target`, `__pycache__`: build products that git ignores; not the `.test-tmp` of the ROOT: the scratch folder of the tests, which
/// other tests of the same run fill and empty while this one walks, so a file read there can vanish under the walk) whose relative path passes `pick`, sorted.
pub(super) fn files(
    root: &Path,
    pick: impl Fn(&str) -> bool,
) -> Result<Vec<(String, PathBuf)>, String> {
    let mut out = Vec::new();
    walk(root, root, &pick, &mut out)?;
    out.sort();
    Ok(out)
}

fn walk(
    root: &Path,
    dir: &Path,
    pick: &dyn Fn(&str) -> bool,
    out: &mut Vec<(String, PathBuf)>,
) -> Result<(), String> {
    let rd = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for e in rd {
        let e = e.map_err(|e| e.to_string())?;
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        let ty = e.file_type().map_err(|e| e.to_string())?;
        if ty.is_dir() {
            // `.test-tmp` is skipped only at the ROOT: a folder of that name deeper in the tree is repo content like any other
            let scratch = dir == root && name == ".test-tmp";
            if !scratch && !matches!(name.as_str(), ".git" | "target" | "__pycache__") {
                walk(root, &p, pick, out)?;
            }
        } else if ty.is_file() {
            let rel = p
                .strip_prefix(root)
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .replace('\\', "/");
            if pick(&rel) {
                out.push((rel, p));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::files;

    /// The scratch folder of the tests at the root is never read: a file there may be gone before it is opened, and it is no content of the repo.
    #[test]
    fn the_scratch_folder_of_the_tests_is_not_walked() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.test-tmp")
            .join(format!("walk-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join(".test-tmp/inner")).expect("mkdir");
        fs::create_dir_all(root.join("sub")).expect("mkdir");
        fs::write(root.join(".test-tmp/inner/vanishing.sh"), "x").expect("write");
        fs::write(root.join("seen.sh"), "x").expect("write");
        fs::write(root.join("sub/also.sh"), "x").expect("write");
        // the same name deeper in the tree is repo content: it is walked (a repo cannot hide names in such a folder)
        fs::create_dir_all(root.join("sub/.test-tmp")).expect("mkdir");
        fs::write(root.join("sub/.test-tmp/nested.sh"), "x").expect("write");
        let found: Vec<String> = files(&root, |_| true)
            .expect("walk")
            .into_iter()
            .map(|(rel, _)| rel)
            .collect();
        let _ = fs::remove_dir_all(&root);
        assert_eq!(found, ["seen.sh", "sub/.test-tmp/nested.sh", "sub/also.sh"]);
    }
}
