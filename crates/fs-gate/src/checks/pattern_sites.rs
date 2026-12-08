//! Pattern: Visitor (the pattern sites of a body: each `match` and `matches!` with the variants it names).

use syn::parse::{ParseStream, Parser};
use syn::visit::Visit;
use syn::{Pat, Token};

use crate::syntax::line;

/// The variants a pattern names, as (type path, variant); `::x` paths name another crate.
fn enums(pat: &Pat, out: &mut Vec<Named>) {
    let mut path = |p: &syn::Path| {
        if p.segments.len() >= 2 && p.leading_colon.is_none() {
            let mut names: Vec<String> = p.segments.iter().map(|s| s.ident.to_string()).collect();
            if let Some(variant) = names.pop() {
                out.push((names, variant));
            }
        }
    };
    match pat {
        Pat::Path(p) => path(&p.path),
        Pat::TupleStruct(p) => {
            path(&p.path);
            p.elems.iter().for_each(|e| enums(e, out));
        }
        Pat::Struct(p) => path(&p.path),
        Pat::Or(p) => p.cases.iter().for_each(|c| enums(c, out)),
        Pat::Tuple(p) => p.elems.iter().for_each(|e| enums(e, out)),
        Pat::Reference(p) => enums(&p.pat, out),
        Pat::Paren(p) => enums(&p.pat, out),
        Pat::Ident(p) => {
            if let Some((_, sub)) = &p.subpat {
                enums(sub, out);
            }
        }
        _ => {}
    }
}

/// `matches!(value, pattern [if guard])`, best effort.
fn matches_pattern(input: ParseStream<'_>) -> syn::Result<Pat> {
    input.parse::<syn::Expr>()?;
    input.parse::<Token![,]>()?;
    let pat = Pat::parse_multi_with_leading_vert(input)?;
    input.parse::<proc_macro2::TokenStream>()?;
    Ok(pat)
}

/// One variant as written: type path and variant name.
pub(super) type Named = (Vec<String>, String);

/// The pattern sites of an item: line and the variants named there.
#[derive(Default)]
pub(super) struct Matches(pub(super) Vec<(usize, Vec<Named>)>);

impl Matches {
    fn site<'p>(&mut self, patterns: impl Iterator<Item = &'p Pat>, at: usize) {
        let mut names = Vec::new();
        patterns.for_each(|p| enums(p, &mut names));
        self.0.push((at, names));
    }
}

impl<'ast> Visit<'ast> for Matches {
    fn visit_expr_match(&mut self, m: &'ast syn::ExprMatch) {
        let at = line(m.match_token.span);
        self.site(m.arms.iter().map(|a| &a.pat), at);
        syn::visit::visit_expr_match(self, m);
    }

    fn visit_macro(&mut self, m: &'ast syn::Macro) {
        if m.path.is_ident("matches") {
            if let Ok(pat) = matches_pattern.parse2(m.tokens.clone()) {
                let at = m.path.segments.first().map_or(1, |s| line(s.ident.span()));
                self.site(std::iter::once(&pat), at);
            }
        }
    }
}
