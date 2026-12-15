//! Pattern: Specification (every `uses: FreeSynergy-Net/<repo>/<path>@<sha>` of the workflow files names a file that exists at that commit; one rule, one place).

use crate::error::Coded;
use crate::remote_file::{Presence, RemoteFile, ORG};
use crate::sink::Sink;
use std::collections::BTreeSet;

const WORKFLOWS: &str = ".github/workflows/";

/// `caller-target-missing{repo,path,sha}` (error) for a file that is not there, `caller-target-unverified{repo,path,sha,cause}` (warning) when it could
/// not be asked. Nothing runs when the view brings no remote source (a check that was not asked to use the network).
pub fn uses(s: &mut Sink) {
    let Some(remote) = s.view.remote_files() else {
        return;
    };
    let mut seen = BTreeSet::new();
    let mut found = Vec::new();
    for path in s.view.workflow_files() {
        if let Some(text) = s.view.read(&path) {
            for f in own_uses(&text) {
                if seen.insert(f.clone()) {
                    found.push(f);
                }
            }
        }
    }
    for f in found {
        // an action folder (no .yml/.yaml) is the file action.yml or action.yaml in it
        let targets: Vec<RemoteFile> = if has_workflow_ext(&f.path) {
            vec![f.clone()]
        } else {
            ["action.yml", "action.yaml"]
                .iter()
                .map(|n| RemoteFile {
                    path: format!("{}/{n}", f.path.trim_end_matches('/')),
                    ..f.clone()
                })
                .collect()
        };
        let answers: Vec<Presence> = targets.iter().map(|t| remote.presence(t)).collect();
        if answers.contains(&Presence::Present) {
            continue;
        }
        let coded = |code: &'static str| {
            Coded::new(code)
                .with("repo", f.repo.as_str())
                .with("path", f.path.as_str())
                .with("sha", f.sha.as_str())
        };
        match answers.iter().find_map(|a| match a {
            Presence::Unknown(why) => Some(why.as_str()),
            _ => None,
        }) {
            Some(why) => s.warn(coded("caller-target-unverified").with("cause", why)),
            None => s.err(coded("caller-target-missing")),
        }
    }
}

fn has_workflow_ext(path: &str) -> bool {
    std::path::Path::new(path)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("yml") || e.eq_ignore_ascii_case("yaml"))
}

/// Every `uses:` line of a workflow text that names a repo of the org at a full SHA (local `./` uses, other owners and `@v1`-style refs are not read).
fn own_uses(text: &str) -> Vec<RemoteFile> {
    text.lines().filter_map(one_line).collect()
}

fn one_line(line: &str) -> Option<RemoteFile> {
    let line = line.split(" #").next().unwrap_or(line);
    let mut rest = line.trim();
    while let Some(r) = rest.strip_prefix("- ") {
        rest = r.trim_start();
    }
    let value = rest.strip_prefix("uses:")?.trim().trim_matches(['"', '\'']);
    let (target, sha) = value.split_once('@')?;
    let mut parts = target.splitn(3, '/');
    let (owner, repo, path) = (parts.next()?, parts.next()?, parts.next()?);
    let full_sha = sha.len() == 40 && sha.chars().all(|c| c.is_ascii_hexdigit());
    (owner.eq_ignore_ascii_case(ORG) && !repo.is_empty() && !path.is_empty() && full_sha).then(
        || RemoteFile {
            repo: repo.to_string(),
            path: path.to_string(),
            sha: sha.to_string(),
        },
    )
}

/// Used by the file lister of a repo view: a direct child of the workflow folder that is a workflow file.
#[must_use]
pub fn is_workflow_file(path: &str) -> bool {
    path.strip_prefix(WORKFLOWS)
        .is_some_and(|n| !n.contains('/') && has_workflow_ext(n))
}
