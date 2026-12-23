//! Pattern: Specification – after the tag, the release is only believed when its run is green for exactly this tag and commit and the release is published with its files. Reads only: no rerun, no publishing.

use crate::gh;
use crate::git;
use crate::meta::{Meta, Reach, Risk};
use crate::poll::Filter;
use crate::steps::ci::{settle, Retry};
use crate::steps::{Frame, Step};
use fs_tool_sys::outcome::{Note, StepResult, Stop};

/// Reads the release run of the tag and the files of the release.
pub struct ReleaseRead;

const SUMS: [&str; 2] = ["SHA256SUMS.txt", "SHA256SUMS.txt.asc"];

/// What is missing of a package release: both checksum files and at least one package.
fn missing(assets: &[String]) -> Option<&'static str> {
    if let Some(m) = SUMS.iter().find(|s| !assets.iter().any(|a| a == *s)) {
        return Some(m);
    }
    let package = |a: &String| {
        let key = a.starts_with("FreeSynergy-release-key");
        let signature = std::path::Path::new(a)
            .extension()
            .is_some_and(|e| e == "asc");
        !key && !signature && !SUMS.contains(&a.as_str())
    };
    (!assets.iter().any(package)).then_some("any package")
}

/// A library release has notes only (no files): said by the caller workflow of the tagged commit.
fn is_library(f: &Frame) -> bool {
    let file = format!("{}:.github/workflows/release.yml", f.head);
    git::out(f.ctx, &f.ctx.target.repo_dir, &["show", &file])
        .is_ok_and(|t| t.lines().any(|l| l.trim() == "kind: library"))
}

impl Step for ReleaseRead {
    fn meta(&self) -> Meta {
        Meta {
            name: "release-read",
            risk: Risk::View,
            reach: Reach::Shared,
            preview: "The release run of {{tag}} is awaited and the files of the release are read.",
            undo: "none",
        }
    }

    fn run(&self, f: &Frame) -> StepResult {
        let t = &f.ctx.target;
        let tag = t.tag();
        let filter = Filter {
            sha: f.head.to_string(),
            branch: Some(tag.clone()),
            workflow: Some("release".into()),
            ..Filter::default()
        };
        let runs = settle(f, "release-read", &t.slug, &filter, Retry::Never)?;
        // `settle` takes skipped and neutral as not red; a release run has to be a success.
        if let Some(r) = runs.iter().find(|r| r.conclusion != "success") {
            return Err(Stop::red(format!(
                "release run #{} of {tag} ended {}",
                r.id, r.conclusion
            )));
        }
        let Some(release) = gh::release_files(f.ctx, &t.slug, &tag)? else {
            return Err(Stop::red(format!("{tag} has no release")));
        };
        if release.draft {
            return Err(Stop::red(format!("release {tag} is still a draft")));
        }
        let names: Vec<String> = release.assets.into_iter().map(|a| a.name).collect();
        if !is_library(f) {
            if let Some(m) = missing(&names) {
                return Err(Stop::red(format!("release {tag} lacks {m}")));
            }
        }
        let ids: Vec<String> = runs.iter().map(|r| format!("#{}", r.id)).collect();
        let note = format!(
            "release {tag}: run {} green, {} files",
            ids.join(", "),
            names.len()
        );
        Ok(Note::text(note.clone()).with("proof-release", note))
    }
}
