//! The checked parameters of a call: every declared parameter is given, none is unknown, each value fits its kind, and no value starts with `-`.
//!
//! Pattern: Specification.

use crate::allow_list::{Kind, Param, Workflow};
use crate::McpError;
use serde_json::{Map, Value};

/// The longest value of a word.
const WORD_MAX: usize = 128;

/// Checks the given object against the declared parameters and returns the values in the declared order.
///
/// # Errors
/// `param-missing`, `param-unknown`, `param-bad` (with the name).
pub fn check(
    workflow: &Workflow,
    given: &Map<String, Value>,
) -> Result<Vec<(String, String)>, McpError> {
    if let Some(extra) = given
        .keys()
        .find(|k| !workflow.params.iter().any(|p| &p.name == *k))
    {
        return Err(McpError::new(
            "param-unknown",
            format!("`{extra}` is no parameter of `{}`", workflow.name),
        ));
    }
    workflow
        .params
        .iter()
        .map(|p| {
            let value = given.get(&p.name).ok_or_else(|| {
                McpError::new("param-missing", format!("`{}` is required", p.name))
            })?;
            Ok((p.name.clone(), text_of(p, value)?))
        })
        .collect()
}

fn text_of(param: &Param, value: &Value) -> Result<String, McpError> {
    let bad = || {
        McpError::new(
            "param-bad",
            format!("`{}` does not fit its kind", param.name),
        )
    };
    let text = match value {
        Value::String(s) => s.clone(),
        Value::Number(n) if param.kind == Kind::Number => n.to_string(),
        _ => return Err(bad()),
    };
    let word = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
    let fits = !text.starts_with('-')
        && match param.kind {
            Kind::Word => {
                !text.is_empty()
                    && text.len() <= WORD_MAX
                    && !text.contains("..")
                    && text != "."
                    && text.chars().all(word)
            }
            Kind::Sha => {
                text.len() == 40
                    && text
                        .bytes()
                        .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            }
            Kind::Number => {
                !text.is_empty() && text.len() <= 12 && text.bytes().all(|b| b.is_ascii_digit())
            }
            Kind::Choice => param.values.contains(&text),
        };
    if fits {
        Ok(text)
    } else {
        Err(bad())
    }
}

/// The argv of a template with every placeholder replaced by its value.
#[must_use]
pub fn fill(template: &[String], values: &[(String, String)]) -> Vec<String> {
    template
        .iter()
        .map(|element| {
            element
                .strip_prefix('{')
                .and_then(|e| e.strip_suffix('}'))
                .and_then(|name| values.iter().find(|(k, _)| k == name))
                .map_or_else(|| element.clone(), |(_, v)| v.clone())
        })
        .collect()
}
