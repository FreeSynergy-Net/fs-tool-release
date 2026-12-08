//! Pattern: Iterator (every `impl <Trait> for <Type>` of a crate outside test code, with the interface crate its trait comes from).

use syn::spanned::Spanned;
use syn::{Item, Type};

use crate::contracts::Contracts;
use crate::subject::{Member, SourceFile};
use crate::syntax::{each_item, line};
use crate::uses::Uses;

/// An impl of a trait of an interface crate.
pub(super) struct Implementation<'a> {
    pub(super) file: &'a SourceFile,
    pub(super) line: usize,
    pub(super) package: String,
    pub(super) name: String,
    pub(super) subject: String,
}

/// The last name of a type, for the place (`Box<T>` = `Box`).
pub(super) fn type_name(ty: &Type) -> String {
    match ty {
        Type::Path(p) => p
            .path
            .segments
            .last()
            .map_or_else(String::new, |s| s.ident.to_string()),
        Type::Reference(r) => format!("&{}", type_name(&r.elem)),
        Type::Slice(s) => format!("[{}]", type_name(&s.elem)),
        _ => "_".to_owned(),
    }
}

/// The traits an interface crate declares itself.
fn own_traits(member: &Member) -> Vec<String> {
    let mut names = Vec::new();
    for file in member.sources() {
        each_item(file, &mut |_, item| {
            if let Item::Trait(t) = item {
                names.push(t.ident.to_string());
            }
        });
    }
    names
}

pub(super) fn of<'a>(member: &'a Member, contracts: &Contracts) -> Vec<Implementation<'a>> {
    let own = contracts
        .interface(&member.name().0)
        .map(|_| own_traits(member))
        .unwrap_or_default();
    let mut out = Vec::new();
    for file in member.sources() {
        let uses = Uses::of(file);
        each_item(file, &mut |scope, item| {
            let Item::Impl(block) = item else { return };
            let Some((path, _)) = &block.trait_ else {
                return;
            };
            if scope.test {
                return;
            }
            let (mut roots, name) = uses.resolve(member, path);
            if own.contains(&name) && roots.is_empty() {
                roots.push(member.name().normal());
            }
            let Some(package) = roots.into_iter().find(|r| contracts.interface(r).is_some()) else {
                return;
            };
            out.push(Implementation {
                file,
                line: line(block.span()),
                package,
                name,
                subject: type_name(&block.self_ty),
            });
        });
    }
    out
}
