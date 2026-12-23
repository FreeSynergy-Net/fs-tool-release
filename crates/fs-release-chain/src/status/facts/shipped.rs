//! Pattern: Facade – the facts of the last two steps of a release: the tag with its release, and the catalog line.

use std::fs;

use crate::ctx::Ctx;
use crate::{gh, git, packages};
use fs_tool_sys::outcome::Stop;

/// The tag on the head and what its release shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shipped {
    NoTag,
    /// The tag is there, the release is missing, a draft or has no files yet.
    TagOnly(String),
    /// The tag, a published release with files.
    Released(String),
}

impl Shipped {
    /// The tag name when there is one.
    #[must_use]
    pub fn tag(&self) -> Option<&str> {
        match self {
            Shipped::NoTag => None,
            Shipped::TagOnly(tag) | Shipped::Released(tag) => Some(tag),
        }
    }
}

/// The package line of the catalog for the tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Catalog {
    /// No catalog checkout given (`--catalog`), or no tag to look for.
    Unread,
    /// The catalog names the tag.
    Current,
    /// The catalog has the package at another tag, or none.
    Behind,
}

/// The newest tag of the remote that points at `head` (peeled), with its release state.
pub(super) fn tag_of(ctx: &Ctx, head: &str) -> Shipped {
    let dir = &ctx.target.repo_dir;
    let Ok(text) = git::out(ctx, dir, &["ls-remote", "--tags", "origin"]) else {
        return Shipped::NoTag;
    };
    let Some(tag) = tags_at(&text, head).pop() else {
        return Shipped::NoTag;
    };
    match gh::release_files(ctx, &ctx.target.slug, &tag) {
        Ok(Some(files)) if !files.draft && !files.assets.is_empty() => Shipped::Released(tag),
        Ok(_) | Err(Stop::Red { .. } | Stop::Halt { .. }) => Shipped::TagOnly(tag),
    }
}

/// The tags of an `ls-remote --tags` answer that point at `head` (an annotated tag by its peeled line), in version order.
fn tags_at(text: &str, head: &str) -> Vec<String> {
    let mut found: Vec<(Option<semver::Version>, String)> = text
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .filter(|(sha, _)| *sha == head)
        .filter_map(|(_, name)| name.strip_prefix("refs/tags/"))
        .map(|name| name.trim_end_matches("^{}").to_string())
        .map(|name| {
            (
                semver::Version::parse(name.trim_start_matches('v')).ok(),
                name,
            )
        })
        .collect();
    found.sort();
    found.dedup();
    found.into_iter().map(|(_, name)| name).collect()
}

/// Does the catalog's `packages.toml` name `tag` for this repo? Uses the one reader of that file, [`packages::set_tag`]:
/// a set that changes nothing means the tag is there already.
pub(super) fn catalog(ctx: &Ctx, shipped: &Shipped) -> Catalog {
    let Some(dir) = &ctx.target.catalog_dir else {
        return Catalog::Unread;
    };
    let Some(tag) = shipped.tag() else {
        return Catalog::Unread;
    };
    let Ok(text) = fs::read_to_string(dir.join("packages.toml")) else {
        return Catalog::Behind;
    };
    match packages::set_tag(&text, &ctx.target.slug, tag) {
        Ok(edit) if !edit.changed => Catalog::Current,
        _ => Catalog::Behind,
    }
}

#[cfg(test)]
mod tests {
    use super::tags_at;

    #[test]
    fn annotated_and_plain_tags_at_the_head_in_version_order() {
        let head = "a".repeat(40);
        let other = "b".repeat(40);
        let text = format!(
            "{other}\trefs/tags/v0.0.1\n{head}\trefs/tags/v0.0.10\n{head}\trefs/tags/v0.0.9^{{}}\n{head}\trefs/tags/v0.0.9\n"
        );
        assert_eq!(tags_at(&text, &head), ["v0.0.9", "v0.0.10"]);
    }
}
