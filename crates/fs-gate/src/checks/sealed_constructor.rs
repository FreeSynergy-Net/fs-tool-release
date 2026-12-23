//! Pattern: Strategy (a sealed constructor or minting door: which forms of making a guarded value may stand where; the list is DATA in `data/sealed-constructors.toml`).
//!
//! Per guarded name (`Caller`, later `Verified`) the data says which forms are forbidden (`literal Caller` = a struct literal, `call Caller::new` = a call of that
//! path, `impl Verifier` = an impl of that trait, a blanket or generic impl included), which folders of the owner crate may hold them, whether tests may, and
//! which files outside the owner crate are allowed (each with a reason). A form anywhere else is a finding. Honest limit: it reads the syntax, not the types
//! (a `use ... as` rename of the guarded name is not followed).

use std::path::Path;

use serde::Deserialize;
use syn::spanned::Spanned;
use syn::visit::Visit;

use crate::check::{Check, Inspection};
use crate::finding::{Evidence, Finding, Findings, Place, Spot};
use crate::names::{CheckId, Fix, ItemPath, Reason, RuleText};
use crate::profile::Allowed;
use crate::subject::{Repo, SourceFile};

const EMBEDDED: &str = include_str!("../../../../data/sealed-constructors.toml");

/// One allowed place outside the owner crate.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OutsideAllow {
    /// The file, relative to the repo root.
    pub path: String,
    /// Why it may (never empty).
    pub reason: String,
}

/// One guarded thing.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sealed {
    pub name: String,
    #[serde(rename = "crate")]
    pub owner: String,
    /// Folders (or files) inside the owner crate where the forms may stand, relative to the crate root.
    pub allowed: Vec<String>,
    /// `literal <Name>`, `call <Name>::<fn>`, `impl <Trait>`.
    pub forbidden: Vec<String>,
    #[serde(default)]
    pub tests_ok: bool,
    #[serde(default)]
    pub outside_allow: Vec<OutsideAllow>,
}

#[derive(Deserialize)]
struct File {
    sealed: Vec<Sealed>,
}

/// The check.
pub struct SealedConstructor {
    list: Vec<Sealed>,
}

impl SealedConstructor {
    /// The id in data.
    pub const ID: CheckId = CheckId::new("sealed-constructor");

    /// The list shipped with the tool.
    ///
    /// # Panics
    /// Never for a shipped list (a test reads it).
    #[must_use]
    pub fn embedded() -> Self {
        Self::parse(EMBEDDED).expect("data/sealed-constructors.toml is valid")
    }

    /// # Errors
    /// The data does not parse, a form is not one of the three kinds, or an allowed file has no reason.
    pub fn parse(text: &str) -> Result<Self, Reason> {
        let file: File = toml::from_str(text).map_err(|e| Reason(e.to_string()))?;
        for s in &file.sealed {
            if s.forbidden.is_empty() || s.allowed.is_empty() {
                return Err(Reason(format!(
                    "{}: `forbidden` and `allowed` need a value",
                    s.name
                )));
            }
            for f in &s.forbidden {
                let ok = f.strip_prefix("literal ").is_some()
                    || f.strip_prefix("impl ").is_some()
                    || f.strip_prefix("call ").is_some_and(|c| c.contains("::"));
                if !ok {
                    return Err(Reason(format!(
                        "{}: unknown form `{f}` (literal X | call X::f | impl T)",
                        s.name
                    )));
                }
            }
            if s.outside_allow.iter().any(|o| o.reason.trim().is_empty()) {
                return Err(Reason(format!(
                    "{}: an outside_allow entry without a reason",
                    s.name
                )));
            }
        }
        Ok(Self { list: file.sealed })
    }
}

/// What one walk over a file saw: (form text, line).
struct Walk<'a> {
    forbidden: &'a [String],
    hits: Vec<(String, usize)>,
}

fn last(path: &syn::Path) -> Option<String> {
    path.segments.last().map(|s| s.ident.to_string())
}

fn tail2(path: &syn::Path) -> Option<String> {
    let n = path.segments.len();
    (n >= 2).then(|| {
        format!(
            "{}::{}",
            path.segments[n - 2].ident,
            path.segments[n - 1].ident
        )
    })
}

impl<'ast> Visit<'ast> for Walk<'_> {
    fn visit_expr_struct(&mut self, node: &'ast syn::ExprStruct) {
        if let Some(name) = last(&node.path) {
            if self
                .forbidden
                .iter()
                .any(|f| f.strip_prefix("literal ") == Some(name.as_str()))
            {
                self.hits
                    .push((format!("literal {name}"), node.span().start().line));
            }
        }
        syn::visit::visit_expr_struct(self, node);
    }

    fn visit_expr_call(&mut self, node: &'ast syn::ExprCall) {
        if let syn::Expr::Path(p) = &*node.func {
            if let Some(t) = tail2(&p.path) {
                if self
                    .forbidden
                    .iter()
                    .any(|f| f.strip_prefix("call ") == Some(t.as_str()))
                {
                    self.hits
                        .push((format!("call {t}"), node.span().start().line));
                }
            }
        }
        syn::visit::visit_expr_call(self, node);
    }

    fn visit_item_impl(&mut self, node: &'ast syn::ItemImpl) {
        // every impl of the trait counts: a blanket (`impl<T> V for T`), a reference or a boxed one included
        if let Some((path, _)) = &node.trait_ {
            if let Some(name) = last(path) {
                if self
                    .forbidden
                    .iter()
                    .any(|f| f.strip_prefix("impl ") == Some(name.as_str()))
                {
                    self.hits
                        .push((format!("impl {name}"), node.span().start().line));
                }
            }
        }
        syn::visit::visit_item_impl(self, node);
    }
}

fn relative(repo: &Path, file: &Path) -> String {
    file.strip_prefix(repo)
        .unwrap_or(file)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Whether `path` (relative to the repo) lies in one of the folders or is one of the files of `allowed` below the crate folder of `member_dir`.
fn under(path: &str, crate_dir: &str, allowed: &[String]) -> bool {
    let rest = if crate_dir.is_empty() {
        Some(path)
    } else {
        path.strip_prefix(&format!("{crate_dir}/"))
    };
    rest.is_some_and(|r| {
        allowed
            .iter()
            .any(|a| r == a || (a.ends_with('/') && r.starts_with(a.as_str())))
    })
}

impl Check for SealedConstructor {
    fn id(&self) -> CheckId {
        Self::ID
    }

    fn rule(&self) -> RuleText {
        RuleText("A sealed value is made only where its owner says: a struct literal, a call or an impl listed in `data/sealed-constructors.toml` stands only in the allowed folders of the owner crate, in tests when the entry says so, and in the listed outside files. Honest limit: it reads syntax, not types (a renamed `use` is not followed).")
    }

    fn fix(&self) -> Fix {
        Fix("Make the value through the owner's door (the link, the verified database), or move the code into the owner crate; an outside file needs an entry with a reason and the advisor rows.")
    }

    fn inspect(&self, repo: &Repo, _allowed: &Allowed) -> Inspection {
        let mut found = Vec::new();
        for member in repo.members() {
            let crate_dir = member_dir(repo, member);
            for (files, is_test) in [(member.sources(), false), (member.tests(), true)] {
                for file in files {
                    self.scan(
                        repo,
                        member.name().0.as_str(),
                        &crate_dir,
                        file,
                        is_test,
                        &mut found,
                    );
                }
            }
        }
        Inspection::Looked(Findings::ordered(found))
    }
}

/// The folder of a crate relative to the repo root (empty for a root crate): the folder part of its first source file below `src/`.
fn member_dir(repo: &Repo, member: &crate::subject::Member) -> String {
    member
        .sources()
        .first()
        .map(|f| relative(repo.root(), &f.path().0))
        .and_then(|p| p.rfind("/src/").map(|i| p[..i].to_owned()))
        .unwrap_or_default()
}

impl SealedConstructor {
    fn scan(
        &self,
        repo: &Repo,
        krate: &str,
        crate_dir: &str,
        file: &SourceFile,
        is_test: bool,
        out: &mut Vec<Finding>,
    ) {
        let rel = relative(repo.root(), &file.path().0);
        for s in &self.list {
            let mut walk = Walk {
                forbidden: &s.forbidden,
                hits: Vec::new(),
            };
            walk.visit_file(file.tree());
            if walk.hits.is_empty() {
                continue;
            }
            let owner = krate.replace('-', "_") == s.owner.replace('-', "_");
            let ok = (owner && under(&rel, crate_dir, &s.allowed))
                || (is_test && s.tests_ok)
                || s.outside_allow.iter().any(|o| o.path == rel);
            if ok {
                continue;
            }
            for (form, line) in walk.hits {
                out.push(Finding {
                    place: Place { krate: crate::names::CrateName(krate.into()), item: ItemPath(format!("{} ({form}) {rel}", s.name)) },
                    spot: Spot { file: file.path().clone(), line },
                    seen: Evidence(format!("`{form}` of the sealed {} outside its allowed places (owner crate {}, folders {:?})", s.name, s.owner, s.allowed)),
                });
            }
        }
    }
}
