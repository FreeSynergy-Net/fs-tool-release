//! TEST VIEW of the structural flow files (never shipped; plan PLAN-toml-only-workflows, joint row of Advisor1 + Advisor2, 23.12.2026).
//!
//! Pattern: Adapter (a test-only bridge, with an end: deleted when no test calls the text view any more, at the latest at the end of
//! W2c). The flow files are TOML; many old tests read them as YAML-style text (`  - step:` lines). `view` renders a parsed flow in that
//! layout so those tests keep their meaning; `to_toml` is the way back for the mutation helpers (edited text -> TOML for the Python
//! checker). It reads only what the helpers hand it (never a YAML file from disk) and is not reachable from any product path.

use std::fmt::Write as _;

use toml::Value;
use toml_edit::{DocumentMut, Item};

/// A parsed flow with the keys in the order of the file (`toml::Table` sorts its keys; the text view must not).
enum Node {
    Map(Vec<(String, Node)>),
    Seq(Vec<Node>),
    Text(String),
    Int(i64),
    Float(f64),
    Bool(bool),
}

fn node_of_value(v: &toml_edit::Value) -> Node {
    use toml_edit::Value as V;
    match v {
        V::String(s) => Node::Text(s.value().clone()),
        V::Integer(i) => Node::Int(*i.value()),
        V::Float(f) => Node::Float(*f.value()),
        V::Boolean(b) => Node::Bool(*b.value()),
        V::Datetime(d) => Node::Text(d.value().to_string()),
        V::Array(a) => Node::Seq(a.iter().map(node_of_value).collect()),
        V::InlineTable(t) => Node::Map(
            t.iter()
                .map(|(k, v)| (k.to_string(), node_of_value(v)))
                .collect(),
        ),
    }
}

fn node_of(item: &Item) -> Node {
    match item {
        Item::Table(t) => Node::Map(t.iter().map(|(k, v)| (k.to_string(), node_of(v))).collect()),
        Item::ArrayOfTables(a) => Node::Seq(
            a.iter()
                .map(|t| Node::Map(t.iter().map(|(k, v)| (k.to_string(), node_of(v))).collect()))
                .collect(),
        ),
        Item::Value(v) => node_of_value(v),
        Item::None => Node::Text(String::new()),
    }
}

/// The flow file text `toml_text` (the `form` marker left out) in the old YAML-style text layout.
pub fn view_text(toml_text: &str) -> String {
    let doc: DocumentMut = toml_text.parse().expect("a flow file is TOML");
    // the comment lines of the file stay in the text (the flows keep rules in their header comments, the tests read them)
    let mut out = String::new();
    for line in toml_text
        .lines()
        .filter(|l| l.trim_start().starts_with('#'))
    {
        out.push_str(line);
        out.push('\n');
    }
    if let Node::Map(entries) = node_of(doc.as_item()) {
        for (k, v) in entries.iter().filter(|(k, _)| k != "form") {
            entry(k, v, 0, &mut out);
        }
    }
    out
}

fn pad(n: usize) -> String {
    " ".repeat(n)
}

fn entry(k: &str, v: &Node, indent: usize, out: &mut String) {
    let key = scalar_key(k);
    match v {
        Node::Map(t) if t.is_empty() => {
            let _ = writeln!(out, "{}{key}: {{}}", pad(indent));
        }
        Node::Map(t) => {
            let _ = writeln!(out, "{}{key}:", pad(indent));
            for (k, v) in step_order(t) {
                entry(k, v, indent + 2, out);
            }
        }
        Node::Seq(a) if a.is_empty() => {
            let _ = writeln!(out, "{}{key}: []", pad(indent));
        }
        Node::Seq(a) => {
            let _ = writeln!(out, "{}{key}:", pad(indent));
            seq(a, indent + 2, out);
        }
        Node::Text(t) if k.ends_with(":adr") => {
            // the ADR numbers are single-quoted in the old files ('0076, 0061'), so that a number stays a text
            let _ = writeln!(out, "{}{key}: '{t}'", pad(indent));
        }
        Node::Text(t) if k.ends_with(":summary") => {
            // the step summaries are double-quoted in most old files
            let _ = writeln!(out, "{}{key}: {}", pad(indent), double_quoted(t));
        }
        Node::Text(t) if t.starts_with("${") => {
            // an expression: single-quoted under `when`, when it holds `: ` or an inner `{` (as in the old files), else plain
            let quote = k == "when" || t.contains(": ") || t[2..].contains('{');
            let shown = if quote { quoted(t) } else { t.clone() };
            let _ = writeln!(out, "{}{key}: {shown}", pad(indent));
        }
        other => {
            let _ = writeln!(out, "{}{key}: {}", pad(indent), scalar(other));
        }
    }
}

/// TOML needs the scalars before the tables, so the file holds `then` before `with`/`set`; the old text layout has `then` after the
/// body keys and before `metadata` (the tests read `then: end` as the end of a step).
fn step_order(t: &[(String, Node)]) -> Vec<(&String, &Node)> {
    let rank = |k: &str| match k {
        "then" => 1,
        "metadata" => 2,
        _ => 0,
    };
    let mut keys: Vec<(&String, &Node)> = t.iter().map(|(k, v)| (k, v)).collect();
    keys.sort_by_key(|(k, _)| rank(k));
    keys
}

fn seq(a: &[Node], indent: usize, out: &mut String) {
    for item in a {
        match item {
            Node::Map(t) if t.len() == 1 => {
                let (k, v) = &t[0];
                let key = scalar_key(k);
                match v {
                    Node::Map(sub) if !sub.is_empty() => {
                        let _ = writeln!(out, "{}- {key}:", pad(indent));
                        for (k, v) in step_order(sub) {
                            entry(k, v, indent + 4, out);
                        }
                    }
                    Node::Map(_) => {
                        let _ = writeln!(out, "{}- {key}: {{}}", pad(indent));
                    }
                    other => {
                        let mut tmp = String::new();
                        entry(k, other, 0, &mut tmp);
                        let body = tmp.replace('\n', &format!("\n{}", pad(indent + 2)));
                        let _ = writeln!(out, "{}- {}", pad(indent), body.trim_end());
                    }
                }
            }
            Node::Map(t) => {
                let mut first = true;
                for (k, v) in t {
                    let mut tmp = String::new();
                    entry(k, v, 0, &mut tmp);
                    let lead = if first {
                        format!("{}- ", pad(indent))
                    } else {
                        pad(indent + 2)
                    };
                    first = false;
                    let body = tmp.replace('\n', &format!("\n{}", pad(indent + 2)));
                    let _ = writeln!(out, "{lead}{}", body.trim_end());
                }
            }
            Node::Seq(inner) => {
                let flow: Vec<String> = inner.iter().map(scalar).collect();
                let _ = writeln!(out, "{}- [{}]", pad(indent), flow.join(", "));
            }
            other => {
                let _ = writeln!(out, "{}- {}", pad(indent), scalar(other));
            }
        }
    }
}

fn scalar_key(k: &str) -> String {
    if k.chars()
        .all(|c| c.is_ascii_alphanumeric() || "-_.:/".contains(c))
        && !k.is_empty()
    {
        k.to_string()
    } else {
        quoted(k)
    }
}

fn scalar(v: &Node) -> String {
    match v {
        Node::Text(s) => text(s),
        Node::Int(i) => i.to_string(),
        Node::Float(f) => f.to_string(),
        Node::Bool(b) => b.to_string(),
        Node::Seq(a) => format!("[{}]", a.iter().map(scalar).collect::<Vec<_>>().join(", ")),
        Node::Map(_) => "{}".to_string(),
    }
}

/// A string as YAML text in the style of the old files: an expression `${ ... }` is plain when it is a simple path, else single-quoted;
/// other text is plain when that reads back as the same string, else double-quoted.
fn text(s: &str) -> String {
    if s.starts_with("${") {
        // a plain path (`${ .input.repo }`) stays plain; an expression with operators is single-quoted
        let simple = s
            .strip_prefix("${ ")
            .and_then(|r| r.strip_suffix(" }"))
            .is_some_and(|r| !r.contains(' '));
        return if simple { s.to_string() } else { quoted(s) };
    }
    let plain_ok = !s.is_empty()
        && !s.contains(": ")
        && !s.contains(" #")
        && !s.contains('\n')
        && !s.ends_with(':')
        && s.trim() == s
        && !s.starts_with(|c: char| "'\"[]{}&*!|>%@`,#?-:".contains(c))
        && !matches!(
            s.to_ascii_lowercase().as_str(),
            "true" | "false" | "yes" | "no" | "null" | "~" | "on" | "off"
        )
        && s.parse::<f64>().is_err();
    if plain_ok {
        s.to_string()
    } else {
        quoted(s)
    }
}

/// The quote style of the old files: single quotes for an expression or a text that starts like a flow collection (when it has no
/// single quote, backslash or line break); double quotes for everything else.
fn quoted(s: &str) -> String {
    let single = !s.contains('\'')
        && !s.contains('\\')
        && !s.contains('\n')
        && (s.starts_with("${") || s.starts_with('{'));
    if single {
        return format!("'{s}'");
    }
    double_quoted(s)
}

fn double_quoted(s: &str) -> String {
    let mut o = String::from("\"");
    for ch in s.chars() {
        match ch {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// Edited YAML-style text back to the structural TOML file the checker reads (the `form` marker first). `None` when the text is not a
/// mapping that TOML can hold (the helper then writes the text as it is, so the checker reports the broken file).
pub fn to_toml(text: &str) -> Option<String> {
    let doc: serde_norway::Value = serde_norway::from_str(text).ok()?;
    let value = convert(&doc)?;
    let mut table = toml::Table::new();
    table.insert("form".to_string(), Value::String("structural".to_string()));
    if let Value::Table(t) = value {
        table.extend(t);
    } else {
        return None;
    }
    toml::to_string(&Value::Table(table)).ok()
}

fn convert(v: &serde_norway::Value) -> Option<Value> {
    use serde_norway::Value as Y;
    Some(match v {
        Y::Null => return None,
        Y::Bool(b) => Value::Boolean(*b),
        Y::Number(n) => n
            .as_i64()
            .map(Value::Integer)
            .or_else(|| n.as_f64().map(Value::Float))?,
        Y::String(s) => Value::String(s.clone()),
        Y::Sequence(s) => Value::Array(s.iter().filter_map(convert).collect()),
        Y::Mapping(m) => {
            let mut t = toml::Table::new();
            for (k, val) in m {
                let key = match k {
                    Y::String(s) => s.clone(),
                    Y::Bool(b) => b.to_string(),
                    other => format!("{other:?}"),
                };
                if let Some(c) = convert(val) {
                    t.insert(key, c);
                }
            }
            Value::Table(t)
        }
        Y::Tagged(t) => return convert(&t.value),
    })
}
