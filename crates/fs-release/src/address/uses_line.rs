//! Pattern: none (the one reader of a `uses: <owner>/fs-release/...@<ref>` line, shared by `aufrufer` and the pin-chain gate).

use fs_release_chain::owner::RELEASE_REPO;

/// The names of the release repo, the current one first. The old one stays readable: it was renamed on 07.12.2026 and states pinned before still say it.
pub(crate) const REPO_NAMES: [&str; 2] = [RELEASE_REPO, "fs-release"];

/// Byte position and length of the first `<release repo>/` of a text, case-insensitive.
pub(crate) fn repo_at(text: &str) -> Option<(usize, usize)> {
    let low = text.to_ascii_lowercase();
    REPO_NAMES
        .iter()
        .filter_map(|n| low.find(&format!("{n}/")).map(|at| (at, n.len())))
        .min()
}

/// `uses: <owner>/fs-release/...@<ref>` without the comment part: the owner (maximal `[A-Za-z0-9-]` run left of
/// `/fs-release/`, left-anchored) and the ref.
#[must_use]
pub fn parse_uses(line: &str) -> Option<(String, String, String)> {
    parse_uses_path(line).map(|(o, n, _, r)| (o, n, r))
}

/// Like [`parse_uses`], plus the path (between `fs-release/` and `@`): `(owner, name, path, ref)`.
#[must_use]
pub fn parse_uses_path(line: &str) -> Option<(String, String, String, String)> {
    let code = line.split_once(" #").map_or(line, |(c, _)| c);
    let target = code
        .trim_start()
        .trim_start_matches("- ")
        .trim_start()
        .strip_prefix("uses:")?
        .trim()
        .trim_matches(|c| c == '"' || c == '\'');
    if target.starts_with("./") {
        return None;
    }
    let (at, len) = repo_at(target)?; // recognised case-insensitively (GitHub resolves owner/repo so), judged exactly by the caller
    let name = target[at..at + len].to_string();
    let before = &target[..at];
    let head = before.strip_suffix('/').unwrap_or(before);
    if head.len() == before.len() && !before.is_empty() {
        return None; // `xfs-release/`: a different name
    }
    let start = head
        .rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .map_or(0, |i| i + 1);
    let owner = head[start..].to_string();
    let rest = &target[at + len + 1..];
    let (path, r) = rest.split_once('@').unwrap_or((rest, ""));
    Some((owner, name, path.to_string(), r.trim().to_string()))
}
