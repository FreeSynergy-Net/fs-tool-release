//! Pattern: Strategy (stop rule 3a of the design review: no crate around data; a library whose items only include a data file is a wrapper, the data is read where it is used).

use syn::{Expr, ExprMacro, Item, Stmt};

use crate::check::{Check, Inspection};
use crate::finding::{Evidence, Finding, Findings, Place, Spot};
use crate::names::{CheckId, Fix, ItemPath, RuleText};
use crate::profile::Allowed;
use crate::subject::Repo;

/// A library crate whose items are only `const`/`static`/trivial `fn` that hand out `include_str!` / `include_bytes!` of a non-Rust file.
pub struct DataOnlyCrate;

impl DataOnlyCrate {
    /// The id in data.
    pub const ID: CheckId = CheckId::new("data-only-crate");
}

/// Whether the expression is exactly `include_str!("x")` or `include_bytes!("x")` of a file that is no `.rs` source (a reference or a block around it counts).
fn includes_data(expr: &Expr) -> bool {
    match expr {
        Expr::Macro(ExprMacro { mac, .. }) => {
            let name = mac.path.segments.last().map(|s| s.ident.to_string());
            matches!(name.as_deref(), Some("include_str" | "include_bytes"))
                && mac.parse_body::<syn::LitStr>().is_ok_and(|path| {
                    std::path::Path::new(&path.value())
                        .extension()
                        .is_none_or(|e| !e.eq_ignore_ascii_case("rs"))
                })
        }
        Expr::Reference(r) => includes_data(&r.expr),
        Expr::Paren(p) => includes_data(&p.expr),
        Expr::Group(g) => includes_data(&g.expr),
        Expr::Block(b) => {
            b.block.stmts.len() == 1
                && matches!(&b.block.stmts[0], Stmt::Expr(e, None) if includes_data(e))
        }
        _ => false,
    }
}

/// Whether one item is a data handout (`Some(true)`), harmless furniture (`Some(false)`) or code (`None`).
fn data_item(item: &Item) -> Option<bool> {
    match item {
        Item::Const(c) => includes_data(&c.expr).then_some(true),
        Item::Static(s) => includes_data(&s.expr).then_some(true),
        Item::Fn(f) => (f.sig.inputs.is_empty()
            && f.block.stmts.len() == 1
            && matches!(&f.block.stmts[0], Stmt::Expr(e, None) if includes_data(e)))
        .then_some(true),
        Item::Use(_) | Item::ExternCrate(_) | Item::Mod(_) => Some(false),
        _ => None,
    }
}

/// Whether an attribute is `#[cfg(test)]` or `#[cfg(all(test, ...))]` (a module that exists only in a test build).
fn is_test_cfg(attr: &syn::Attribute) -> bool {
    if !attr.path().is_ident("cfg") {
        return false;
    }
    let Ok(expr) = attr.parse_args::<proc_macro2::TokenStream>() else {
        return false;
    };
    let text = expr.to_string().replace(' ', "");
    text == "test" || (text.starts_with("all(test,") && text.ends_with(')'))
}

/// Counts the data handouts and notes code, looking INSIDE inline modules (a file module is another source file; a `#[cfg(test)]` module is no code of the crate).
fn tally(items: &[Item], handouts: &mut usize, code: &mut bool) {
    for item in items {
        if let Item::Mod(m) = item {
            if m.attrs.iter().any(is_test_cfg) {
                continue;
            }
            if let Some((_, inner)) = &m.content {
                tally(inner, handouts, code);
            }
            continue;
        }
        match data_item(item) {
            Some(true) => *handouts += 1,
            Some(false) => {}
            None => *code = true,
        }
    }
}

impl Check for DataOnlyCrate {
    fn id(&self) -> CheckId {
        Self::ID
    }

    fn rule(&self) -> RuleText {
        RuleText("No crate around data: a library whose items only include a data file (`include_str!`, `include_bytes!` of a file that is no Rust source) wraps data in code; the data stays a file and is read by whoever uses it (CLAUDE.md section 7a.13 and the sheet rule; looks at the syntax only, blind for a macro that builds the path or the text).")
    }

    fn fix(&self) -> Fix {
        Fix("Delete the crate: keep the data file in the repo (a sheet module: `commands.toml`, `metainfo.xml`, data at the root) and let the consumer read it where it is used.")
    }

    fn inspect(&self, repo: &Repo, _allowed: &Allowed) -> Inspection {
        let mut found = Vec::new();
        for member in repo.members() {
            if member.library().is_none() {
                continue;
            }
            let mut handouts = 0usize;
            let mut code = false;
            let mut first = None;
            for file in member.sources() {
                let before = handouts;
                tally(&file.tree().items, &mut handouts, &mut code);
                if handouts > before {
                    first.get_or_insert_with(|| file.path().clone());
                }
            }
            if handouts > 0 && !code {
                found.push(Finding {
                    place: Place {
                        krate: member.name().clone(),
                        item: ItemPath("crate".into()),
                    },
                    spot: Spot {
                        file: first.expect("a handout has a file"),
                        line: 1,
                    },
                    seen: Evidence(format!(
                        "{handouts} item(s) that only include a data file and no code: a crate around data"
                    )),
                });
            }
        }
        Inspection::Looked(Findings::ordered(found))
    }
}
