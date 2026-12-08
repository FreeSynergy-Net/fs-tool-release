//! Pattern: Strategy (an implementor of a contract trait whose tests do not call the kit; a trait without a kit is listed as debt).

use syn::visit::Visit;
use syn::{Item, Visibility};

use super::implementations::{self, Implementation};
use crate::check::{Check, Inspection};
use crate::contracts::{Contracts, Kit};
use crate::finding::{Evidence, Finding, Findings, Place, Spot};
use crate::names::{CheckId, Fix, ItemPath, RuleText};
use crate::profile::Allowed;
use crate::subject::{Member, Repo, SourceFile};
use crate::syntax::{each_item, line};
use crate::uses::Uses;

/// AT-3: implementors without a run of the conformance kit, and traits without a kit.
pub struct KitRun {
    contracts: Contracts,
}

impl KitRun {
    /// The id in data.
    pub const ID: CheckId = CheckId::new("kit-run");

    /// With the list of contracts it judges against.
    #[must_use]
    pub fn new(contracts: Contracts) -> Self {
        Self { contracts }
    }
}

/// Looks for a call (or macro call) of the kit entry.
struct Calls<'a> {
    member: &'a Member,
    uses: &'a Uses,
    /// The re-exports of the crate under test.
    own: &'a Uses,
    kit: &'a Kit,
    seen: bool,
}

impl Calls<'_> {
    fn path(&mut self, path: &syn::Path) {
        let wanted = self.kit.krate.normal();
        let (roots, name) = self.uses.resolve(self.member, path);
        self.seen |= name == self.kit.called() && roots.contains(&wanted);
        if let Some(full) = self.own.behind(self.member, &self.uses.expand(path)) {
            self.seen |= full.last().is_some_and(|n| n == self.kit.called())
                && full
                    .first()
                    .is_some_and(|r| self.member.package(r) == wanted);
        }
    }
}

impl<'ast> Visit<'ast> for Calls<'_> {
    fn visit_expr_path(&mut self, e: &'ast syn::ExprPath) {
        self.path(&e.path);
    }

    fn visit_macro(&mut self, m: &'ast syn::Macro) {
        self.path(&m.path);
    }
}

fn called_in_tests(member: &Member, kit: &Kit) -> bool {
    let own = Uses::reexports(member);
    let in_file = |file: &SourceFile, all: bool| {
        let uses = Uses::of(file);
        let mut calls = Calls {
            member,
            uses: &uses,
            own: &own,
            kit,
            seen: false,
        };
        each_item(file, &mut |scope, item| {
            if (all || scope.test) && !matches!(item, Item::Mod(_)) {
                calls.visit_item(item);
            }
        });
        calls.seen
    };
    member.tests().iter().any(|f| in_file(f, true))
        || member.sources().iter().any(|f| in_file(f, false))
}

fn finding(member: &Member, file: &SourceFile, at: usize, item: String, seen: String) -> Finding {
    Finding {
        place: Place {
            krate: member.name().clone(),
            item: ItemPath(item),
        },
        spot: Spot {
            file: file.path().clone(),
            line: at,
        },
        seen: Evidence(seen),
    }
}

impl KitRun {
    fn implementor(&self, member: &Member, i: &Implementation<'_>) -> Option<Finding> {
        let item = format!("{}: {}", i.subject, i.name);
        let kits = self.contracts.kits(&i.package, &i.name);
        let seen = match kits.first() {
            None => format!("{item}: trait has no kit (debt)"),
            Some(c) if !kits.iter().any(|k| called_in_tests(member, &k.kit)) => {
                format!("{item}: tests do not call {}", c.kit.entry.0)
            }
            Some(_) => return None,
        };
        Some(finding(member, i.file, i.line, item, seen))
    }

    /// The traits an interface crate offers without a kit.
    fn debt(&self, member: &Member, found: &mut Vec<Finding>) {
        for file in member.sources() {
            each_item(file, &mut |scope, item| {
                let Item::Trait(t) = item else { return };
                let name = t.ident.to_string();
                if scope.test
                    || !matches!(t.vis, Visibility::Public(_))
                    || !self.contracts.kits(&member.name().0, &name).is_empty()
                {
                    return;
                }
                found.push(finding(
                    member,
                    file,
                    line(t.ident.span()),
                    format!("trait {name}"),
                    format!("pub trait {name} has no kit (debt)"),
                ));
            });
        }
    }
}

impl Check for KitRun {
    fn id(&self) -> CheckId {
        Self::ID
    }

    fn rule(&self) -> RuleText {
        RuleText("Every implementor runs the conformance kit of its trait; every contract trait has a kit (blind for a kit call hidden inside another macro, and for which type the call tests).")
    }

    fn fix(&self) -> Fix {
        Fix("Call the kit in the tests of this crate; for a trait without a kit, write the kit first.")
    }

    fn inspect(&self, repo: &Repo, _allowed: &Allowed) -> Inspection {
        let mut found = Vec::new();
        for member in repo.members() {
            for i in implementations::of(member, &self.contracts) {
                found.extend(self.implementor(member, &i));
            }
            if self.contracts.interface(&member.name().0).is_some() {
                self.debt(member, &mut found);
            }
        }
        Inspection::Looked(Findings::ordered(found))
    }
}
