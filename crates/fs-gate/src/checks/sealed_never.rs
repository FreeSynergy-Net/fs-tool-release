//! Pattern: Visitor (the `never` forms of a sealed value: they stand nowhere, the owner crate and tests included).
//!
//! `derive T` (the guarded type derives T), `impl-for T` (an impl of trait T for the guarded type) and `arg f=Path::g` (every call of `f`, as a function or a
//! method, has an argument that is a call of `Path::g`). Honest limit: syntax, not types (a renamed `use` or a value held in a variable is not followed).

use syn::spanned::Spanned;
use syn::visit::Visit;

use super::sealed_forms::{impl_name, last, names_in, Scope};

/// What one walk for the `never` forms saw: (form text, line). Applies to every file of every crate.
pub(super) struct NeverWalk<'a> {
    pub(super) name: &'a str,
    pub(super) never: &'a [String],
    pub(super) hits: Vec<(String, usize, String)>,
    pub(super) scope: Scope,
}

/// Whether `path` ends with the segments of `want` (`Purpose::catalog`).
fn ends_with(path: &syn::Path, want: &str) -> bool {
    let wanted: Vec<&str> = want.split("::").collect();
    let have: Vec<String> = path.segments.iter().map(|s| s.ident.to_string()).collect();
    have.len() >= wanted.len()
        && have[have.len() - wanted.len()..]
            .iter()
            .map(String::as_str)
            .eq(wanted.iter().copied())
}

/// The traits named by `derive(..)` in an attribute, also when it is wrapped in `cfg_attr(cond, derive(..), ..)` (any depth): (trait, line).
fn derived_in(meta: &syn::Meta) -> Vec<(String, usize)> {
    let syn::Meta::List(list) = meta else {
        return Vec::new();
    };
    let line = list.span().start().line;
    if list.path.is_ident("derive") {
        let parsed = list.parse_args_with(
            syn::punctuated::Punctuated::<syn::Path, syn::Token![,]>::parse_terminated,
        );
        return parsed.map_or_else(
            |_| Vec::new(),
            |paths| paths.iter().filter_map(last).map(|t| (t, line)).collect(),
        );
    }
    if list.path.is_ident("cfg_attr") {
        let parsed = list.parse_args_with(
            syn::punctuated::Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated,
        );
        // the first meta is the condition, the others are the attributes applied when it holds
        return parsed.map_or_else(
            |_| Vec::new(),
            |metas| metas.iter().skip(1).flat_map(derived_in).collect(),
        );
    }
    Vec::new()
}

impl NeverWalk<'_> {
    fn derives(&mut self, ident: &syn::Ident, attrs: &[syn::Attribute]) {
        if ident != self.name {
            return;
        }
        for attr in attrs {
            for (t, line) in derived_in(&attr.meta) {
                if self
                    .never
                    .iter()
                    .any(|f| f.strip_prefix("derive ") == Some(t.as_str()))
                {
                    self.hits
                        .push((format!("derive {t}"), line, self.scope.path()));
                }
            }
        }
    }

    /// A call of `f` (function path or method) with the arguments `args`: every `arg f=Path::g` form needs an argument that calls `Path::g`.
    fn call_of(&mut self, f: &str, args: &[&syn::Expr], line: usize) {
        for form in self.never {
            let Some((func, want)) = form.strip_prefix("arg ").and_then(|a| a.split_once('='))
            else {
                continue;
            };
            if func != f {
                continue;
            }
            let passes = args.iter().any(|a| {
                matches!(a, syn::Expr::Call(c) if matches!(&*c.func, syn::Expr::Path(p) if ends_with(&p.path, want)))
            });
            if !passes {
                self.hits
                    .push((format!("arg {func}={want}"), line, self.scope.path()));
            }
        }
    }
}

impl<'ast> Visit<'ast> for NeverWalk<'_> {
    fn visit_item_struct(&mut self, node: &'ast syn::ItemStruct) {
        self.derives(&node.ident, &node.attrs);
        syn::visit::visit_item_struct(self, node);
    }

    fn visit_item_enum(&mut self, node: &'ast syn::ItemEnum) {
        self.derives(&node.ident, &node.attrs);
        syn::visit::visit_item_enum(self, node);
    }

    fn visit_item_impl(&mut self, node: &'ast syn::ItemImpl) {
        if let Some((path, _)) = &node.trait_ {
            if let Some(t) = last(path) {
                if names_in(&node.self_ty).iter().any(|n| n == self.name)
                    && self
                        .never
                        .iter()
                        .any(|f| f.strip_prefix("impl-for ") == Some(t.as_str()))
                {
                    self.hits.push((
                        format!("impl-for {t}"),
                        node.span().start().line,
                        self.scope.path(),
                    ));
                }
            }
        }
        self.scope.enter(format!("impl {}", impl_name(node)));
        syn::visit::visit_item_impl(self, node);
        self.scope.leave();
    }

    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        self.scope.enter(format!("fn {}", node.sig.ident));
        syn::visit::visit_item_fn(self, node);
        self.scope.leave();
    }

    fn visit_impl_item_fn(&mut self, node: &'ast syn::ImplItemFn) {
        self.scope.enter(format!("fn {}", node.sig.ident));
        syn::visit::visit_impl_item_fn(self, node);
        self.scope.leave();
    }

    fn visit_trait_item_fn(&mut self, node: &'ast syn::TraitItemFn) {
        self.scope.enter(format!("fn {}", node.sig.ident));
        syn::visit::visit_trait_item_fn(self, node);
        self.scope.leave();
    }

    fn visit_item_mod(&mut self, node: &'ast syn::ItemMod) {
        self.scope.enter(format!("mod {}", node.ident));
        syn::visit::visit_item_mod(self, node);
        self.scope.leave();
    }

    fn visit_expr_call(&mut self, node: &'ast syn::ExprCall) {
        if let syn::Expr::Path(p) = &*node.func {
            if let Some(f) = last(&p.path) {
                let args: Vec<&syn::Expr> = node.args.iter().collect();
                self.call_of(&f, &args, node.span().start().line);
            }
        }
        syn::visit::visit_expr_call(self, node);
    }

    fn visit_expr_method_call(&mut self, node: &'ast syn::ExprMethodCall) {
        let args: Vec<&syn::Expr> = node.args.iter().collect();
        self.call_of(&node.method.to_string(), &args, node.span().start().line);
        syn::visit::visit_expr_method_call(self, node);
    }
}
