//! Pattern: Specification (is a module of a crate reachable from outside: declared `pub`, or something of it re-exported by `pub use`).

use std::collections::BTreeSet;

use syn::{Item, UseTree, Visibility};

use crate::subject::Member;
use crate::syntax::each_item;

pub(super) struct Reachable(BTreeSet<Vec<String>>);

fn heads(tree: &UseTree, prefix: &[String], out: &mut BTreeSet<Vec<String>>) {
    match tree {
        UseTree::Path(p) => {
            let name = p.ident.to_string();
            if name == "self" || name == "crate" {
                let base = if name == "crate" { &[] } else { prefix };
                heads(&p.tree, base, out);
            } else {
                let mut next = prefix.to_vec();
                next.push(name);
                out.insert(next.clone());
                heads(&p.tree, &next, out);
            }
        }
        UseTree::Group(g) => g.items.iter().for_each(|t| heads(t, prefix, out)),
        _ => {}
    }
}

impl Reachable {
    pub(super) fn of(member: &Member) -> Self {
        let mut open = BTreeSet::new();
        for file in member.sources() {
            each_item(file, &mut |scope, item| match item {
                Item::Mod(m) if matches!(m.vis, Visibility::Public(_)) => {
                    let mut path = scope.module.clone();
                    path.push(m.ident.to_string());
                    open.insert(path);
                }
                Item::Use(u) if matches!(u.vis, Visibility::Public(_)) => {
                    heads(&u.tree, &scope.module, &mut open);
                }
                _ => {}
            });
        }
        Self(open)
    }

    pub(super) fn is(&self, module: &[String]) -> bool {
        (1..=module.len()).all(|n| self.0.contains(&module[..n]))
    }
}
