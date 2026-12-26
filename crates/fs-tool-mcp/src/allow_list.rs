//! The allow list: which workflows the server may start, as data. A workflow is a fixed command (argv template), its typed parameters and two settings:
//! `writes` (it changes something outside the run folder) and `require_dry_run` (default true: a real run of a writing workflow needs a finished dry run first).
//! A placeholder is a WHOLE element `{name}` of the argv, so a value can never add or split arguments.
//!
//! Pattern: Specification (the file is checked once when it is read).

use crate::McpError;
use serde::Deserialize;

/// The kind of a parameter value (each has a fixed pattern; a value never starts with `-`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// Letters, digits and `. _ -`, at most 128 characters; no `/`, no `..`, not `.` alone (a word is never a path).
    Word,
    /// Exactly 40 hex digits.
    Sha,
    /// Digits only, at most 12.
    Number,
    /// One of the words in `values`.
    Choice,
}

/// One declared parameter; all parameters are required.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Param {
    /// The name.
    pub name: String,
    /// The kind of value.
    pub kind: Kind,
    /// The allowed words of a [`Kind::Choice`].
    #[serde(default)]
    pub values: Vec<String>,
    /// What it is, for the caller.
    #[serde(default)]
    pub description: String,
}

/// One workflow the server may start.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Workflow {
    /// The name a caller uses.
    pub name: String,
    /// What it does.
    pub description: String,
    /// It changes something outside the run folder.
    #[serde(default)]
    pub writes: bool,
    /// A real run of a writing workflow needs a finished dry run of the same parameters (default true).
    #[serde(default = "yes")]
    pub require_dry_run: bool,
    /// The environment variables passed to the command (everything else is dropped).
    #[serde(default = "default_env")]
    pub env: Vec<String>,
    /// The command: the program name (no path) and its arguments, a placeholder is a whole element `{name}`.
    pub run: Vec<String>,
    /// The dry-run command, same placeholders; required when `writes` and `require_dry_run`.
    #[serde(default)]
    pub dry_run: Vec<String>,
    /// The parameters.
    #[serde(default, rename = "param")]
    pub params: Vec<Param>,
}

fn yes() -> bool {
    true
}

fn default_env() -> Vec<String> {
    vec!["PATH".to_owned(), "HOME".to_owned(), "LANG".to_owned()]
}

#[derive(Deserialize)]
struct File {
    #[serde(default, rename = "workflow")]
    workflows: Vec<Workflow>,
}

/// Reads and checks the allow-list text.
///
/// # Errors
/// `allow-list-bad` with what is wrong: a parse error, a duplicate name, a program with a path, a placeholder that names no parameter or is only part of an
/// element, a choice without values, a writing workflow that requires a dry run and has none.
pub fn parse(text: &str) -> Result<Vec<Workflow>, McpError> {
    let file: File = toml::from_str(text).map_err(|e| bad(e.to_string()))?;
    for (i, w) in file.workflows.iter().enumerate() {
        if file.workflows[..i].iter().any(|o| o.name == w.name) {
            return Err(bad(format!("the workflow `{}` is named twice", w.name)));
        }
        check(w)?;
    }
    Ok(file.workflows)
}

fn bad(message: String) -> McpError {
    McpError::new("allow-list-bad", message)
}

fn check(w: &Workflow) -> Result<(), McpError> {
    let simple = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    };
    if !simple(&w.name) {
        return Err(bad(format!(
            "the name `{}` is not letters, digits, - and _",
            w.name
        )));
    }
    for template in [&w.run, &w.dry_run] {
        if let Some(program) = template.first() {
            if program.contains('/') || program.contains('\\') || program.starts_with('{') {
                return Err(bad(format!(
                    "the program of `{}` must be a plain name",
                    w.name
                )));
            }
        }
        for element in template {
            let open = element.contains('{') || element.contains('}');
            match element.strip_prefix('{').and_then(|e| e.strip_suffix('}')) {
                Some(name) if w.params.iter().any(|p| p.name == name) => {}
                _ if open => {
                    return Err(bad(format!(
                        "`{element}` in `{}` is no whole placeholder of a declared parameter",
                        w.name
                    )))
                }
                _ => {}
            }
        }
    }
    if w.run.is_empty() {
        return Err(bad(format!("`{}` has no command", w.name)));
    }
    if w.writes && w.require_dry_run && w.dry_run.is_empty() {
        return Err(bad(format!(
            "`{}` writes and requires a dry run but has no dry-run command",
            w.name
        )));
    }
    if w.params
        .iter()
        .any(|p| p.kind == Kind::Choice && p.values.is_empty())
    {
        return Err(bad(format!("a choice of `{}` has no values", w.name)));
    }
    Ok(())
}
