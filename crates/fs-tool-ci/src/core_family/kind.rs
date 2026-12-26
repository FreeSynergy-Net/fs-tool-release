//! Pattern: Specification (the rule of the object kind repos: no old time or id crate, the model at its new version, only the value crates of the new families).

use super::data::Kind;

/// Every finding of this rule starts with it, so the run names the right reason.
pub const MARK: &str = "object kind: ";

/// A version `x[.y[.z]]` (a missing part is 0; a pre-release or build suffix is dropped); `*` and `x` are 0.
#[must_use]
pub fn version(text: &str) -> Option<(u64, u64, u64)> {
    let core = text.trim().split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let mut next = || match parts.next() {
        None | Some("" | "*" | "x" | "X") => Some(0),
        Some(n) => n.parse::<u64>().ok(),
    };
    Some((next()?, next()?, next()?))
}

/// The lower bound of a requirement: the highest start of its comparators (`>=`, `>`, `=`, `^`, `~` or bare); `None` when no comparator has a start (`<1`, empty).
fn lower_bound(req: &str) -> Option<(u64, u64, u64)> {
    req.split(',')
        .map(str::trim)
        .filter(|c| !c.starts_with('<'))
        .filter_map(|c| version(c.trim_start_matches(['>', '=', '^', '~', ' '])))
        .max()
}

/// Every dependency of a manifest: its crate name (the `package` rename when there is one) and its entry.
fn entries(doc: &toml::Table) -> Vec<(String, &toml::Value)> {
    let kinds = ["dependencies", "dev-dependencies", "build-dependencies"];
    let mut holders: Vec<&toml::Table> = vec![doc];
    if let Some(toml::Value::Table(targets)) = doc.get("target") {
        holders.extend(targets.values().filter_map(toml::Value::as_table));
    }
    let mut tables: Vec<&toml::Table> = holders
        .iter()
        .flat_map(|h| kinds.iter().filter_map(|k| h.get(*k)?.as_table()))
        .collect();
    tables.extend(
        doc.get("workspace")
            .and_then(|w| w.get("dependencies"))
            .and_then(toml::Value::as_table),
    );
    tables
        .iter()
        .flat_map(|t| t.iter())
        .map(|(key, v)| {
            let name = v
                .get("package")
                .and_then(toml::Value::as_str)
                .unwrap_or(key);
            (name.to_string(), v)
        })
        .collect()
}

/// Whether the entry of the model crate is acceptable: bound to the checkout (`path`, or `workspace = true` whose root entry is judged on its own), or a requirement
/// whose lower bound reaches `min`. A `git` source or an entry with neither is not.
fn model_ok(entry: &toml::Value, min: (u64, u64, u64)) -> bool {
    if entry.get("git").is_some() {
        return false;
    }
    if entry.get("path").is_some()
        || entry.get("workspace").and_then(toml::Value::as_bool) == Some(true)
    {
        return true;
    }
    let req = entry
        .as_str()
        .or_else(|| entry.get("version").and_then(toml::Value::as_str));
    req.and_then(lower_bound).is_some_and(|lb| lb >= min)
}

/// The findings of one manifest of a kind repo: one self-explaining line each.
#[must_use]
pub fn findings(kind: &Kind, rel: &str, doc: &toml::Table) -> Vec<String> {
    let min = version(&kind.model_min).unwrap_or((0, 0, 0));
    let mut out = Vec::new();
    for (name, entry) in entries(doc) {
        if kind.deny_crates.contains(&name) {
            out.push(format!("{MARK}{rel}: {name} is a direct dependency of an object kind (the kind uses fs-core-time for time and the object id of the model; the old crates are not used)"));
        } else if name == kind.model_crate {
            if !model_ok(entry, min) {
                out.push(format!("{MARK}{rel}: {name} needs a requirement whose lower bound is at least {} (the new object model), or a path", kind.model_min));
            }
        } else if (name.starts_with("fs-core-") || name.starts_with("fs-engine-"))
            && !kind.family_allow.contains(&name)
        {
            out.push(format!("{MARK}{rel}: {name} is a crate of the new core an object kind may not use (a kind sits on the model and on {})", kind.family_allow.join(", ")));
        }
    }
    out.sort();
    out.dedup();
    out
}
