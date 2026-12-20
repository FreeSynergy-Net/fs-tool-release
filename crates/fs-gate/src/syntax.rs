//! Pattern: Visitor (one walk over the items of a file, with module path and "is test code"; every check uses the same walk).

use syn::{Attribute, Item, Meta};

use crate::subject::SourceFile;

/// Where an item stands.
#[derive(Clone, Debug, Default)]
pub struct Scope {
    pub module: Vec<String>,
    pub test: bool,
}

impl Scope {
    /// `a::b::<name>`.
    #[must_use]
    pub fn item(&self, name: &str) -> String {
        let mut parts = self.module.clone();
        parts.push(name.to_owned());
        parts.join("::")
    }
}

/// `#[test]`, `#[cfg(test)]` or `#[cfg(all(test, ..))]`.
#[must_use]
pub fn is_test(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|a| match &a.meta {
        Meta::Path(p) => p.segments.last().is_some_and(|s| s.ident == "test"),
        Meta::List(l) if l.path.is_ident("cfg") => {
            let text = l.tokens.to_string().replace(' ', "");
            text == "test" || text.starts_with("all(test") || text.starts_with("any(test")
        }
        _ => false,
    })
}

/// The doc lines of these attributes.
#[must_use]
pub fn docs(attrs: &[Attribute]) -> Vec<String> {
    attrs
        .iter()
        .filter(|a| a.path().is_ident("doc"))
        .filter_map(|a| match &a.meta {
            Meta::NameValue(n) => match &n.value {
                syn::Expr::Lit(syn::ExprLit {
                    lit: syn::Lit::Str(s),
                    ..
                }) => Some(s.value()),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

fn attrs_of(item: &Item) -> &[Attribute] {
    match item {
        Item::Fn(i) => &i.attrs,
        Item::Impl(i) => &i.attrs,
        Item::Mod(i) => &i.attrs,
        Item::Trait(i) => &i.attrs,
        Item::Macro(i) => &i.attrs,
        Item::Use(i) => &i.attrs,
        _ => &[],
    }
}

/// Every item of the file, inline modules included.
pub fn each_item<'a>(file: &'a SourceFile, see: &mut impl FnMut(&Scope, &'a Item)) {
    let scope = Scope {
        module: file.module().to_vec(),
        test: is_test(&file.tree().attrs),
    };
    walk(&file.tree().items, &scope, see);
}

fn walk<'a>(items: &'a [Item], scope: &Scope, see: &mut impl FnMut(&Scope, &'a Item)) {
    for item in items {
        let mut here = scope.clone();
        here.test |= is_test(attrs_of(item));
        see(&here, item);
        if let Item::Mod(m) = item {
            if let Some((_, inner)) = &m.content {
                here.module.push(m.ident.to_string());
                walk(inner, &here, see);
            }
        }
    }
}

/// The line of a span.
#[must_use]
pub fn line(span: proc_macro2::Span) -> usize {
    span.start().line
}

/// Every string literal below `node`, with its line (a `Visit` over the literals only).
pub fn string_literals<'a, T>(
    node: &'a T,
    walk: impl FnOnce(&mut Literals, &'a T),
) -> Vec<(String, usize)> {
    let mut found = Literals(Vec::new());
    walk(&mut found, node);
    found.0
}

/// The literals a [`string_literals`] walk collected.
pub struct Literals(Vec<(String, usize)>);

impl<'ast> syn::visit::Visit<'ast> for Literals {
    fn visit_lit_str(&mut self, lit: &'ast syn::LitStr) {
        self.0.push((lit.value(), line(lit.span())));
    }
}
