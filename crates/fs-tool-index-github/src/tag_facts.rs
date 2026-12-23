//! Pattern: Adapter (what GitHub says about one tag: the commit an annotated tag points to, and whether that commit is on main).

use crate::collect_error::CollectError;
use crate::releases::GhReleases;
use crate::tag_words::text;

impl GhReleases {
    /// The commit an ANNOTATED tag points to; `Err` is an API failure, `Ok(Err(why))` a refusal (lightweight tag, or not an annotated tag object).
    pub(crate) fn tag_commit(
        &self,
        slug: &str,
        tag: &str,
    ) -> Result<Result<String, String>, CollectError> {
        let reference = self.api(&format!("repos/{slug}/git/ref/tags/{tag}"), false)?;
        let object = reference.get("object").ok_or("the tag ref has no object")?;
        if text(object, "type")? != "tag" {
            return Ok(Err("the tag is not annotated".into()));
        }
        let tag_object = self.api(
            &format!("repos/{slug}/git/tags/{}", text(object, "sha")?),
            false,
        )?;
        let target = tag_object
            .get("object")
            .ok_or("the tag object has no target")?;
        if text(target, "type")? != "commit" {
            return Ok(Err("the tag does not point to a commit".into()));
        }
        Ok(Ok(text(target, "sha")?.to_string()))
    }

    /// Is the commit on main? `compare/<commit>...heads/main` says `ahead` or `identical` when it is; `behind` and `diverged` mean it is NOT.
    pub(crate) fn on_main(&self, slug: &str, commit: &str) -> Result<bool, CollectError> {
        let answer = self.api(
            &format!("repos/{slug}/compare/{commit}...heads/main"),
            false,
        )?;
        Ok(matches!(text(&answer, "status")?, "ahead" | "identical"))
    }
}
