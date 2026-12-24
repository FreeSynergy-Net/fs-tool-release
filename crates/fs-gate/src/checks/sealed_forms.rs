//! Pattern: Visitor (the `forbidden` forms of a sealed value: a struct literal, a path to a function, an impl of a trait, a `use ... as` rename of a guarded name; they may stand in the allowed places).
//!
//! A path to `X::f` counts wherever it stands as an expression: a call, a function pointer (`let f = X::f;`), a qualified path (`<X>::f`, `<X as T>::f`). Every hit knows
//! whether it stands inside an item marked `#[cfg(test)]`. Honest limit: syntax, not types (a value held in a variable, a type alias, a macro that builds the path are not followed;
//! a `use ... as` rename of a guarded name is refused instead).

use syn::spanned::Spanned;
use syn::visit::Visit;

/// What one walk over a file saw: (form text, line, inside an item marked `#[cfg(test)]`).
pub(super) struct Walk<'a> {
    pub(super) forbidden: &'a [String],
    pub(super) hits: Vec<(String, usize, bool)>,
    /// How many `#[cfg(test)]` items the walk is inside.
    pub(super) depth: usize,
}

/// Whether `attrs` hold `#[cfg(test)]` exactly (not `cfg(not(test))`, not a feature).
pub(super) fn is_cfg_test(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|a| {
        a.path().is_ident("cfg") && a.parse_args::<syn::Ident>().is_ok_and(|i| i == "test")
    })
}

pub(super) fn last(path: &syn::Path) -> Option<String> {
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

/// `X::f` of an expression path: written `A::X::f` / `X::f`, or qualified `<X>::f` / `<X as T>::f`.
fn function_path(node: &syn::ExprPath) -> Option<String> {
    if let Some(q) = &node.qself {
        let who = match &*q.ty {
            syn::Type::Path(t) => last(&t.path),
            _ => None,
        }?;
        // `<X as T>::f` has the trait path before `f` in the path; `<X>::f` only `f`
        return Some(format!("{who}::{}", last(&node.path)?));
    }
    tail2(&node.path)
}

impl Walk<'_> {
    fn hit(&mut self, form: String, line: usize) {
        self.hits.push((form, line, self.depth > 0));
    }

    /// Names that the forms guard: the type of a `literal`/`call`, the trait of an `impl`.
    fn guarded(&self, name: &str) -> bool {
        self.forbidden.iter().any(|f| {
            f.strip_prefix("literal ") == Some(name)
                || f.strip_prefix("impl ") == Some(name)
                || f.strip_prefix("call ")
                    .and_then(|c| c.split_once("::"))
                    .is_some_and(|(t, _)| t == name)
        })
    }
}

impl<'ast> Visit<'ast> for Walk<'_> {
    fn visit_expr_struct(&mut self, node: &'ast syn::ExprStruct) {
        if let Some(name) = last(&node.path) {
            if self
                .forbidden
                .iter()
                .any(|f| f.strip_prefix("literal ") == Some(name.as_str()))
            {
                self.hit(format!("literal {name}"), node.span().start().line);
            }
        }
        syn::visit::visit_expr_struct(self, node);
    }

    fn visit_expr_path(&mut self, node: &'ast syn::ExprPath) {
        if let Some(t) = function_path(node) {
            if self
                .forbidden
                .iter()
                .any(|f| f.strip_prefix("call ") == Some(t.as_str()))
            {
                self.hit(format!("call {t}"), node.span().start().line);
            }
        }
        syn::visit::visit_expr_path(self, node);
    }

    fn visit_use_tree(&mut self, node: &'ast syn::UseTree) {
        if let syn::UseTree::Rename(r) = node {
            let name = r.ident.to_string();
            if self.guarded(&name) {
                self.hit(format!("rename {name}"), r.span().start().line);
            }
        }
        syn::visit::visit_use_tree(self, node);
    }

    fn visit_item_impl(&mut self, node: &'ast syn::ItemImpl) {
        let marked = is_cfg_test(&node.attrs);
        self.depth += usize::from(marked);
        // every impl of the trait counts: a blanket (`impl<T> V for T`), a reference or a boxed one included
        if let Some((path, _)) = &node.trait_ {
            if let Some(name) = last(path) {
                if self
                    .forbidden
                    .iter()
                    .any(|f| f.strip_prefix("impl ") == Some(name.as_str()))
                {
                    self.hit(format!("impl {name}"), node.span().start().line);
                }
            }
        }
        syn::visit::visit_item_impl(self, node);
        self.depth -= usize::from(marked);
    }

    fn visit_item_mod(&mut self, node: &'ast syn::ItemMod) {
        let marked = is_cfg_test(&node.attrs);
        self.depth += usize::from(marked);
        syn::visit::visit_item_mod(self, node);
        self.depth -= usize::from(marked);
    }

    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        let marked = is_cfg_test(&node.attrs);
        self.depth += usize::from(marked);
        syn::visit::visit_item_fn(self, node);
        self.depth -= usize::from(marked);
    }
}
