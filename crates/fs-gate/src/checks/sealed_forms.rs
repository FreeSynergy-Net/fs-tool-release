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
    pub(super) hits: Vec<(String, usize, bool, String)>,
    /// How many `#[cfg(test)]` items the walk is inside.
    pub(super) depth: usize,
    /// The items the walk is inside (module, impl, function names): the stable place of a hit, which does not move when lines above it change.
    pub(super) scope: Scope,
}

/// The names of the items around a hit; `path()` is the key of the place in the stock (no line numbers).
#[derive(Default)]
pub(super) struct Scope(Vec<String>);

impl Scope {
    pub(super) fn enter(&mut self, name: impl Into<String>) {
        self.0.push(name.into());
    }

    pub(super) fn leave(&mut self) {
        self.0.pop();
    }

    pub(super) fn path(&self) -> String {
        if self.0.is_empty() {
            "-".to_owned()
        } else {
            self.0.join("::")
        }
    }
}

/// The key of a place in the stock: no line number (an edit above a stocked mint must not make it new): the guarded name, the form, the file, the enclosing items, and the
/// ordinal of the hit with that form in that scope of that file (a further mint in the same place is the second and is new). The line stays in the `Spot` of the finding.
#[derive(Default)]
pub(super) struct Counter(std::collections::BTreeMap<String, usize>);

impl Counter {
    pub(super) fn key(&mut self, name: &str, form: &str, rel: &str, scope: &str) -> String {
        let base = format!("{name} ({form}) {rel} in {scope}");
        let n = self.0.entry(base.clone()).or_insert(0);
        *n += 1;
        format!("{base} #{n}")
    }
}

/// The name an impl is told by in a scope: its self type (`Verified`, `Box<Verified>` as `Box`), else `impl`.
pub(super) fn impl_name(node: &syn::ItemImpl) -> String {
    names_in(&node.self_ty)
        .into_iter()
        .next()
        .unwrap_or_else(|| "impl".to_owned())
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

/// The type names a self type of an impl is made of: `Verified`, `Box<Verified>`, `&Verified`, `Arc<Mutex<Verified>>`.
pub(super) fn names_in(ty: &syn::Type) -> Vec<String> {
    match ty {
        syn::Type::Path(p) => {
            let mut out: Vec<String> = last(&p.path).into_iter().collect();
            for seg in &p.path.segments {
                if let syn::PathArguments::AngleBracketed(a) = &seg.arguments {
                    for arg in &a.args {
                        if let syn::GenericArgument::Type(t) = arg {
                            out.extend(names_in(t));
                        }
                    }
                }
            }
            out
        }
        syn::Type::Reference(r) => names_in(&r.elem),
        syn::Type::Paren(p) => names_in(&p.elem),
        syn::Type::Group(g) => names_in(&g.elem),
        syn::Type::Tuple(t) => t.elems.iter().flat_map(names_in).collect(),
        syn::Type::Array(a) => names_in(&a.elem),
        syn::Type::Slice(s) => names_in(&s.elem),
        _ => Vec::new(),
    }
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
        self.hits
            .push((form, line, self.depth > 0, self.scope.path()));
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
            // `as _` brings no name into scope: it hides nothing and is fine
            if r.rename != "_" && self.guarded(&name) {
                self.hit(format!("rename {name}"), r.span().start().line);
            }
        }
        syn::visit::visit_use_tree(self, node);
    }

    fn visit_item_impl(&mut self, node: &'ast syn::ItemImpl) {
        let marked = is_cfg_test(&node.attrs);
        self.depth += usize::from(marked);
        self.scope.enter(format!("impl {}", impl_name(node)));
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
        self.scope.leave();
        self.depth -= usize::from(marked);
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

    fn visit_item_type(&mut self, node: &'ast syn::ItemType) {
        // `type V = Verified;` hides the name like a rename does: refused (an alias of a wrapper, a tuple or a reference as well)
        if let Some(name) = names_in(&node.ty).into_iter().find(|n| self.guarded(n)) {
            self.hit(format!("alias {name}"), node.span().start().line);
        }
        syn::visit::visit_item_type(self, node);
    }

    fn visit_item_mod(&mut self, node: &'ast syn::ItemMod) {
        let marked = is_cfg_test(&node.attrs);
        self.depth += usize::from(marked);
        self.scope.enter(format!("mod {}", node.ident));
        syn::visit::visit_item_mod(self, node);
        self.scope.leave();
        self.depth -= usize::from(marked);
    }

    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        let marked = is_cfg_test(&node.attrs);
        self.depth += usize::from(marked);
        self.scope.enter(format!("fn {}", node.sig.ident));
        syn::visit::visit_item_fn(self, node);
        self.scope.leave();
        self.depth -= usize::from(marked);
    }
}
