//! Pattern: Adapter (the flow files in the structural TOML form read as the same kinds of name as the old YAML text: step ids, call
//! targets, case labels, `with` keys, `set` keys). The file is read with the `toml` crate, never line by line, so a quoted key or an
//! inline table is seen like any other; a shape the reader does not know is an error (fail closed), never a silent gap.

use toml::Value;

use super::kinds::is_ident;

/// The kind of name read from a flow.
#[derive(Clone, Copy)]
pub(super) enum Kind {
    Step,
    Call,
    Case,
    With,
    Set,
}

/// The names of one kind in a TOML flow, each with its place (`do.<step>.<key>...`), in file order.
///
/// # Errors
/// The text is not TOML, `do` is not a list of one-key tables, or a `switch` is not a list of one-key tables.
pub(super) fn names(text: &str, kind: Kind) -> Result<Vec<(String, String)>, String> {
    let doc: Value = toml::from_str(text).map_err(|e| format!("not TOML: {e}"))?;
    let mut out = Vec::new();
    if let (Kind::Step, Some(steps)) = (kind, doc.get("do")) {
        let steps = steps.as_array().ok_or("`do` is not a list")?;
        for step in steps {
            let table = step.as_table().ok_or("a step of `do` is not a table")?;
            if table.len() != 1 {
                return Err("a step of `do` must hold exactly one key, its id".to_string());
            }
            let id = table.keys().next().ok_or("empty step")?;
            if is_ident(id) {
                out.push((format!("do.{id}"), id.clone()));
            }
        }
    }
    walk(&doc, "", kind, &mut out)?;
    Ok(out)
}

fn walk(v: &Value, path: &str, kind: Kind, out: &mut Vec<(String, String)>) -> Result<(), String> {
    match v {
        Value::Table(t) => {
            for (key, child) in t {
                let here = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                // directly under `do[N]` a key is the id of a step (a step may be called `switch` or `with`), never a block
                let step_level = path.starts_with("do[") && !path.contains('.');
                match (kind, if step_level { "" } else { key.as_str() }, child) {
                    (Kind::Call, "call", Value::String(s)) => {
                        if let Some(target) = s.split(':').next().filter(|x| is_ident(x)) {
                            out.push((here.clone(), target.to_string()));
                        }
                    }
                    (Kind::With, "with", Value::Table(c)) | (Kind::Set, "set", Value::Table(c)) => {
                        out.extend(
                            c.keys()
                                .filter(|k| is_ident(k))
                                .map(|k| (here.clone(), k.clone())),
                        );
                    }
                    (Kind::Case, "switch", Value::Array(cases)) => {
                        for case in cases {
                            let table =
                                case.as_table().ok_or("a case of `switch` is not a table")?;
                            if table.len() != 1 {
                                return Err(
                                    "a case of `switch` must hold exactly one key, its label"
                                        .to_string(),
                                );
                            }
                            if let Some(label) = table.keys().next().filter(|k| is_ident(k)) {
                                out.push((here.clone(), label.clone()));
                            }
                        }
                    }
                    (Kind::Case, "switch", _) => {
                        return Err("`switch` is not a list of cases".to_string())
                    }
                    _ => {}
                }
                walk(child, &here, kind, out)?;
            }
        }
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                walk(item, &format!("{path}[{i}]"), kind, out)?;
            }
        }
        _ => {}
    }
    Ok(())
}
