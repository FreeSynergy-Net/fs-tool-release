//! Pattern: Adapter – the class of a head for a rebase carry: the diff `base..head` of the repo is turned into the changes the classifier
//! (`fs-tool-review-depth`) judges, with the class data and the security list of the NEW `origin/main` of the release checkout. Fail closed:
//! data that cannot be read, or a diff git cannot show, is no carry. Only the class "security" refuses a carry here; the rows a class needs
//! were counted when the old head was reviewed.

use fs_tool_allow_list::Listed;
use fs_tool_review_depth::{classify, parse, Change, Class, Status};
use fs_tool_sys::outcome::Stop;
use fs_tool_sys::owner::RELEASE_REPO;

use crate::approval::covered::git_out;
use crate::ctx::Ctx;
use crate::git;
use crate::preapproved::LIST_BRANCH;

/// A file of the release checkout on `origin/main`.
fn release_file(ctx: &Ctx, path: &str) -> Result<String, Stop> {
    let spec = format!("refs/remotes/origin/{LIST_BRANCH}:{path}");
    let o = git::raw(ctx, &ctx.target.release_dir, &["show", &spec])?;
    if o.ok() {
        Ok(o.stdout)
    } else {
        Err(Stop::red(format!(
            "carry-class: {path} cannot be read on origin/{LIST_BRANCH} of the {RELEASE_REPO} checkout"
        )))
    }
}

/// The status letter of `git diff --name-status` and its paths, as one change without the flags.
fn change_of(line: &str) -> Option<Change> {
    let mut cells = line.split('\t');
    let status = cells.next()?;
    let first = cells.next()?;
    let mut change = Change::modified(first);
    match status.chars().next()? {
        'A' => change.status = Status::Added,
        'D' => change.status = Status::Deleted,
        'R' | 'C' => {
            change.status = Status::Renamed;
            change.old_path = Some(first.to_string());
            change.path = cells.next()?.to_string();
        }
        _ => {}
    }
    Some(change)
}

/// Sets the flags of the loosened tests from the lines of a zero-context diff: a deleted `#[test]`, an added `#[ignore`, an added `continue-on-error`.
fn flag(changes: &mut [Change], diff: &str) {
    let mut at: Option<usize> = None;
    for line in diff.lines() {
        if let Some(rest) = line.strip_prefix("diff --git ") {
            let path = rest.rsplit_once(" b/").map_or("", |(_, b)| b);
            at = changes.iter().position(|c| c.path == path);
        } else if let Some(change) = at.and_then(|i| changes.get_mut(i)) {
            let removed = line.starts_with('-') && !line.starts_with("---");
            let added = line.starts_with('+') && !line.starts_with("+++");
            change.removed_test |= removed && line.contains("#[test]");
            change.added_ignore |= added && line.contains("#[ignore");
            change.added_continue_on_error |= added && line.contains("continue-on-error");
        }
    }
}

/// The class of `base..head` of the repo under the data of the new `origin/main` (no proof is claimed: a pins or format change is looked at as a normal one).
///
/// # Errors
/// [`Stop::Red`] when the data or the diff cannot be read.
pub fn class_of(ctx: &Ctx, base: &str, head: &str) -> Result<Class, Stop> {
    let data = parse(&release_file(ctx, "data/review-depth.toml")?)
        .map_err(|e| Stop::red(format!("carry-class: data/review-depth.toml: {e}")))?;
    let slug = &ctx.target.slug;
    let listed = Listed::parse(
        &release_file(ctx, "data/security-list.toml")?,
        fs_tool_sys::slug::name(slug),
    );
    let range = format!("{base}..{head}");
    let names = git_out(
        ctx,
        &[
            "-c",
            "core.quotepath=off",
            "diff",
            "--name-status",
            "-M",
            "--no-ext-diff",
            &range,
        ],
    )?;
    let mut changes: Vec<Change> = names.lines().filter_map(change_of).collect();
    let text = git_out(
        ctx,
        &[
            "-c",
            "core.quotepath=off",
            "diff",
            "-U0",
            "-M",
            "--no-ext-diff",
            &range,
        ],
    )?;
    flag(&mut changes, &text);
    let owner = slug.split('/').next().unwrap_or_default();
    let tools = [
        format!("{owner}/{RELEASE_REPO}"),
        format!("{owner}/fs-tool-ci"),
    ];
    let tools: Vec<&str> = tools.iter().map(String::as_str).collect();
    Ok(classify(&changes, &data, &listed, slug, &tools).class)
}
