//! Pattern: Symbol Table (the `use` lines of one file, so that a name written in code can be traced to its crate).

use std::collections::BTreeMap;

use syn::visit::Visit;
use syn::{Item, UseTree, Visibility};

use crate::subject::{Member, SourceFile};
use crate::syntax::is_test;

#[derive(Default)]
pub(crate) struct Uses {
    named: BTreeMap<String, Vec<String>>,
    globs: Vec<String>,
    skip_tests: bool,
}

impl<'ast> Visit<'ast> for Uses {
    fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
        self.tree(&mut Vec::new(), &item.tree);
    }

    fn visit_item_mod(&mut self, item: &'ast syn::ItemMod) {
        if !(self.skip_tests && is_test(&item.attrs)) {
            syn::visit::visit_item_mod(self, item);
        }
    }
}

impl Uses {
    pub(crate) fn of(file: &SourceFile) -> Self {
        let mut uses = Self::default();
        uses.visit_file(file.tree());
        uses
    }

    /// The `use` lines outside `#[cfg(test)]` modules (a test import must not rename what the code means).
    pub(crate) fn outside_tests(file: &SourceFile) -> Self {
        let mut uses = Self {
            skip_tests: true,
            ..Self::default()
        };
        uses.visit_file(file.tree());
        uses
    }

    /// The first names of the glob imports.
    pub(crate) fn globs(&self) -> impl Iterator<Item = &String> {
        self.globs.iter()
    }

    /// The full path a name was imported as.
    pub(crate) fn named(&self, alias: &str) -> Option<&[String]> {
        self.named.get(alias).map(Vec::as_slice)
    }

    /// Names with the `use` line of the first one put in front.
    pub(crate) fn expand_names(&self, mut segments: Vec<String>) -> Vec<String> {
        if let Some(full) = segments.first().and_then(|f| self.named.get(f)) {
            segments.splice(0..1, full.iter().cloned());
        }
        segments
    }

    /// The `pub use` lines at the root of a crate: what it offers under its own name.
    pub(crate) fn reexports(member: &Member) -> Self {
        let mut uses = Self::default();
        for file in member.sources().iter().filter(|f| f.module().is_empty()) {
            for item in &file.tree().items {
                if let Item::Use(u) = item {
                    if matches!(u.vis, Visibility::Public(_)) {
                        uses.visit_item_use(u);
                    }
                }
            }
        }
        uses
    }

    /// A path through a re-export of the own crate (`own::alias::x`), written as what it stands for. `None`: it is no such path.
    pub(crate) fn behind(&self, member: &Member, path: &[String]) -> Option<Vec<String>> {
        let [root, alias, rest @ ..] = path else {
            return None;
        };
        if member.package(root) != member.name().normal() {
            return None;
        }
        let mut full = self.named.get(alias)?.clone();
        full.extend_from_slice(rest);
        Some(full)
    }

    fn tree(&mut self, prefix: &mut Vec<String>, tree: &UseTree) {
        match tree {
            UseTree::Path(p) => {
                prefix.push(p.ident.to_string());
                self.tree(prefix, &p.tree);
                prefix.pop();
            }
            UseTree::Name(n) => self.name(prefix, &n.ident.to_string(), &n.ident.to_string()),
            UseTree::Rename(r) => self.name(prefix, &r.ident.to_string(), &r.rename.to_string()),
            UseTree::Glob(_) => self.globs.extend(prefix.first().cloned()),
            UseTree::Group(g) => g.items.iter().for_each(|t| self.tree(prefix, t)),
        }
    }

    fn name(&mut self, prefix: &[String], ident: &str, alias: &str) {
        let mut full = prefix.to_vec();
        let alias = match (ident, prefix.last()) {
            // `use a::b::{self}` brings `b`
            ("self", Some(last)) => last.clone(),
            _ => {
                full.push(ident.to_owned());
                alias.to_owned()
            }
        };
        self.named.insert(alias, full);
    }

    /// The path with its `use` line put in front.
    pub(crate) fn expand(&self, path: &syn::Path) -> Vec<String> {
        let segments = path.segments.iter().map(|s| s.ident.to_string()).collect();
        if path.leading_colon.is_none() {
            self.expand_names(segments)
        } else {
            segments
        }
    }

    /// The packages a written path may come from, and its last name. A bare name is tried against the glob imports.
    pub(crate) fn resolve(&self, member: &Member, path: &syn::Path) -> (Vec<String>, String) {
        let segments = self.expand(path);
        let last = segments.last().cloned().unwrap_or_default();
        let roots = match segments.as_slice() {
            [] => Vec::new(),
            [_] => self.globs.iter().map(|g| member.package(g)).collect(),
            [first, ..] => vec![member.package(first)],
        };
        (roots, last)
    }
}
