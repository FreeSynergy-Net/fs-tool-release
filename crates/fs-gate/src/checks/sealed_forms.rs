//! Pattern: Visitor (the `forbidden` forms of a sealed value: a struct literal, a call of a path, an impl of a trait; they may stand in the allowed places).
//!
//! Honest limit: syntax, not types (a `use ... as` rename of the guarded name is not followed).

use syn::spanned::Spanned;
use syn::visit::Visit;

/// What one walk over a file saw: (form text, line).
pub(super) struct Walk<'a> {
    pub(super) forbidden: &'a [String],
    pub(super) hits: Vec<(String, usize)>,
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
