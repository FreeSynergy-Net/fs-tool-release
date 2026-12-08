//! Pattern: Symbol Table (which enum of a crate a written path means: same-named enums stay apart, an enum of another crate is not ours).

use std::collections::{BTreeMap, BTreeSet};

use syn::Item;

use crate::subject::Member;
use crate::syntax::each_item;
use crate::uses::Uses;

/// An enum of the crate: the module it is declared in, and its name.
pub(super) type Identity = (Vec<String>, String);

/// The enums and modules of one crate.
pub(super) struct Enums<'a> {
    member: &'a Member,
    declared: BTreeMap<String, BTreeSet<Vec<String>>>,
    /// Enums that declare they can grow (`#[non_exhaustive]`).
    growing: BTreeSet<Identity>,
    modules: BTreeSet<Vec<String>>,
    offered: Uses,
}

impl<'a> Enums<'a> {
    pub(super) fn of(member: &'a Member) -> Self {
        let mut declared: BTreeMap<String, BTreeSet<Vec<String>>> = BTreeMap::new();
        let mut modules = BTreeSet::new();
        let mut growing = BTreeSet::new();
        for file in member.sources() {
            modules.insert(file.module().to_vec());
            each_item(file, &mut |scope, item| match item {
                Item::Enum(e) if !scope.test => {
                    let at = scope.module.clone();
                    if e.attrs.iter().any(|a| a.path().is_ident("non_exhaustive")) {
                        growing.insert((at.clone(), e.ident.to_string()));
                    }
                    declared.entry(e.ident.to_string()).or_default().insert(at);
                }
                Item::Mod(m) => {
                    let mut path = scope.module.clone();
                    path.push(m.ident.to_string());
                    modules.insert(path);
                }
                _ => {}
            });
        }
        Self {
            member,
            declared,
            growing,
            modules,
            offered: Uses::reexports(member),
        }
    }

    pub(super) fn grows(&self, identity: &Identity) -> bool {
        self.growing.contains(identity)
    }

    /// The module a prefix points to, seen from `at`. `None`: it leads out of the crate.
    fn module(&self, at: &[String], prefix: &[String]) -> Option<Vec<String>> {
        let (first, rest) = prefix.split_first()?;
        let (mut base, rest) = match first.as_str() {
            "self" => (at.to_vec(), rest),
            "super" => {
                let ups = prefix.iter().take_while(|s| *s == "super").count();
                (at[..at.len().saturating_sub(ups)].to_vec(), &prefix[ups..])
            }
            name if self.member.package(name) == self.member.name().normal() => (Vec::new(), rest),
            _ => {
                let mut child = at.to_vec();
                child.push(first.clone());
                if !self.modules.contains(&child) {
                    return None;
                }
                (child, rest)
            }
        };
        base.extend_from_slice(rest);
        Some(base)
    }

    /// The enum a type path (already put through the `use` lines) means in module `at`.
    /// `None`: no enum of this crate, or two of that name and no way to tell.
    pub(super) fn find(&self, uses: &Uses, at: &[String], path: &[String]) -> Option<Identity> {
        let (name, prefix) = path.split_last()?;
        let all = self.declared.get(name)?;
        let only = || all.first().filter(|_| all.len() == 1).cloned();
        let module = if prefix.is_empty() {
            // a bare name: declared here, or brought by a glob of the own crate
            if all.contains(at) {
                Some(at.to_vec())
            } else {
                let own_glob = uses
                    .globs()
                    .any(|g| self.module(at, std::slice::from_ref(g)).is_some());
                only().filter(|_| own_glob)
            }
        } else {
            let wanted = self.module(at, prefix)?;
            if all.contains(&wanted) {
                Some(wanted)
            } else {
                // declared elsewhere and offered here by `pub use`
                only().or_else(|| {
                    let mut offered = self.offered.named(name)?.to_vec();
                    offered.pop();
                    let module = self.module(&[], &offered)?;
                    all.contains(&module).then_some(module)
                })
            }
        };
        module.map(|m| (m, name.clone()))
    }
}
