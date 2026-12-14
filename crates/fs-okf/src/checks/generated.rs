//! Pattern: Specification – "a generated page is never edited by hand": its `generated.hash` is the SHA-256 of its body; the interim seed pages are accepted but counted (old stock) until they are regenerated.

use std::fmt::Write;

use sha2::{Digest, Sha256};
use yaml_serde::Value;

use crate::bundle::Bundle;
use crate::check::Check;
use crate::finding::{Finding, RuleId};

/// The generator whose pages carry a hash (`process:okf-generate`, with or without a version after it).
const GENERATOR: &str = "process:okf-generate";
/// The hand-checked interim seed of the first round.
const INTERIM: &str = "process:okf-seed-interim";
/// The command that rewrites a generated page.
const REGENERATE: &str = "fs-okf generate --org FreeSynergy-Net --out <knowledge-dir>";

/// The content hash of a page body, `sha256:<hex>` (the form stored in `generated.hash`).
#[must_use]
pub fn body_hash(body: &str) -> String {
    let digest = Sha256::digest(body.as_bytes());
    let hex = digest.iter().fold(String::new(), |mut acc, b| {
        let _ = write!(acc, "{b:02x}");
        acc
    });
    format!("sha256:{hex}")
}

pub struct Generated;

impl Check for Generated {
    fn rule(&self) -> RuleId {
        RuleId::new("generated-hash")
    }

    fn run(&self, bundle: &Bundle) -> Vec<Finding> {
        let hash_rule = self.rule();
        let interim_rule = RuleId::new("generated-interim");
        let by_rule = RuleId::new("generated-by");
        let mut out = Vec::new();
        for page in &bundle.pages {
            let Some(Value::Mapping(generated)) = page.front.get("generated") else {
                continue;
            };
            let by = generated.get("by").and_then(Value::as_str).unwrap_or("");
            if by == INTERIM {
                out.push(Finding::new(
                    &page.path,
                    &interim_rule,
                    "interim seed page, to be regenerated (P-3)",
                ));
            } else if by.starts_with(GENERATOR) {
                let want = body_hash(&page.body);
                match generated.get("hash").and_then(Value::as_str) {
                    Some(have) if have == want => {}
                    Some(_) => out.push(Finding::new(
                        &page.path,
                        &hash_rule,
                        format!("body does not match generated.hash (hand edit?): regenerate with `{REGENERATE}`"),
                    )),
                    None => out.push(Finding::new(
                        &page.path,
                        &hash_rule,
                        format!("generated page has no generated.hash: regenerate with `{REGENERATE}`"),
                    )),
                }
            } else {
                out.push(Finding::new(
                    &page.path,
                    &by_rule,
                    format!("unknown generator `{by}`"),
                ));
            }
        }
        out
    }
}
