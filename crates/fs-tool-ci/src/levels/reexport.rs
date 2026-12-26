//! Pattern: Parser (the re-exports of a Rust source file, read from its syntax tree: `pub use` trees, `pub extern crate`, the local aliases that stand for another crate,
//! and the types a `pub type`, `pub const` or `pub static` hands out).

use std::collections::BTreeMap;

use proc_macro2::Span;
use syn::spanned::Spanned;
use syn::visit::Visit;
use syn::{Item, UseTree, Visibility};

/// What a source file says about other crates.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Source {
    /// `(line, crate name as written)` for every crate a `pub use`, a `pub extern crate`, or the type of a `pub type`, `pub const` or `pub static` reaches.
    /// A name may still be an alias: see [`resolve_crate`].
    pub exports: Vec<(usize, String)>,
    /// The local names that stand for another crate: `use fs_x as a;`, `extern crate fs_x as a;`, also inside a group and also `pub`. Name to crate, both hyphenated.
    pub aliases: BTreeMap<String, String>,
}

fn dashed(ident: &str) -> String {
    ident.replace('_', "-")
}

fn is_crate_word(ident: &str) -> bool {
    ["crate", "self", "super", "Self"].contains(&ident)
}

fn line_of(span: Span) -> usize {
    span.start().line
}

/// The crates a use tree reaches (its first path segments, group item by group item).
fn tree_crates(tree: &UseTree, first: bool, out: &mut Vec<String>) {
    match tree {
        UseTree::Path(p) => {
            if first && !is_crate_word(&p.ident.to_string()) {
                out.push(dashed(&p.ident.to_string()));
            }
        }
        UseTree::Name(n) => {
            if first && !is_crate_word(&n.ident.to_string()) {
                out.push(dashed(&n.ident.to_string()));
            }
        }
        UseTree::Rename(r) => {
            if first && !is_crate_word(&r.ident.to_string()) {
                out.push(dashed(&r.ident.to_string()));
            }
        }
        UseTree::Glob(_) => {}
        UseTree::Group(g) => {
            for item in &g.items {
                tree_crates(item, first, out);
            }
        }
    }
}

/// `use fs_x as a`, `use fs_x::inner as a`, also inside a group: every rename whose path starts at a crate.
fn tree_aliases(tree: &UseTree, root: Option<&str>, out: &mut BTreeMap<String, String>) {
    match tree {
        UseTree::Path(p) => {
            let id = p.ident.to_string();
            let root = root
                .map(str::to_string)
                .or_else(|| (!is_crate_word(&id)).then_some(id));
            tree_aliases(&p.tree, root.as_deref(), out);
        }
        UseTree::Rename(r) => {
            let id = r.ident.to_string();
            let from = root
                .map(str::to_string)
                .or_else(|| (!is_crate_word(&id)).then_some(id));
            if let Some(from) = from {
                let name = r.rename.to_string();
                if name != "_" {
                    out.insert(dashed(&name), dashed(&from));
                }
            }
        }
        UseTree::Group(g) => {
            for item in &g.items {
                tree_aliases(item, root, out);
            }
        }
        UseTree::Name(_) | UseTree::Glob(_) => {}
    }
}

/// The first segment of every path inside a type.
struct TypePaths(Vec<String>);

impl<'ast> Visit<'ast> for TypePaths {
    fn visit_path(&mut self, path: &'ast syn::Path) {
        if let Some(first) = path.segments.first() {
            let id = first.ident.to_string();
            if !is_crate_word(&id) {
                self.0.push(dashed(&id));
            }
        }
        syn::visit::visit_path(self, path);
    }
}

fn type_crates(ty: &syn::Type) -> Vec<String> {
    let mut v = TypePaths(Vec::new());
    v.visit_type(ty);
    v.0
}

fn is_pub(vis: &Visibility) -> bool {
    matches!(vis, Visibility::Public(_))
}

fn read_items(items: &[Item], out: &mut Source) {
    for item in items {
        let line = line_of(item.span());
        match item {
            Item::Use(u) => {
                tree_aliases(&u.tree, None, &mut out.aliases);
                if is_pub(&u.vis) {
                    let mut crates = Vec::new();
                    tree_crates(&u.tree, true, &mut crates);
                    out.exports.extend(crates.into_iter().map(|c| (line, c)));
                }
            }
            Item::ExternCrate(e) => {
                let id = e.ident.to_string();
                if let Some((_, name)) = &e.rename {
                    out.aliases.insert(dashed(&name.to_string()), dashed(&id));
                }
                if is_pub(&e.vis) && !is_crate_word(&id) {
                    out.exports.push((line, dashed(&id)));
                }
            }
            Item::Type(t) if is_pub(&t.vis) => out
                .exports
                .extend(type_crates(&t.ty).into_iter().map(|c| (line, c))),
            Item::Const(c) if is_pub(&c.vis) => out
                .exports
                .extend(type_crates(&c.ty).into_iter().map(|c| (line, c))),
            Item::Static(s) if is_pub(&s.vis) => out
                .exports
                .extend(type_crates(&s.ty).into_iter().map(|c| (line, c))),
            Item::Mod(m) => {
                if let Some((_, inner)) = &m.content {
                    read_items(inner, out);
                }
            }
            _ => {}
        }
    }
}

/// Reads a source file.
///
/// # Errors
/// The text of the syntax error: a file that does not parse is no pass (the gate answers "cannot read").
pub fn read(text: &str) -> Result<Source, String> {
    let file = syn::parse_file(text).map_err(|e| e.to_string())?;
    let mut out = Source::default();
    read_items(&file.items, &mut out);
    Ok(out)
}

/// A name of a `pub use` path followed to the crate it stands for: through a local alias (`use fs_x as a`) and through a rename of the manifest (`r = { package = "fs-x" }`).
#[must_use]
pub fn resolve_crate(
    name: &str,
    aliases: &BTreeMap<String, String>,
    renames: &BTreeMap<String, String>,
) -> String {
    let mut current = name.to_string();
    for _ in 0..4 {
        match aliases.get(&current).or_else(|| renames.get(&current)) {
            Some(next) if *next != current => current.clone_from(next),
            _ => break,
        }
    }
    current
}
