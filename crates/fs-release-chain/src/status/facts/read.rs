//! Pattern: Facade – reads the facts of one branch ONCE, with the readers the chain already has (git, `gh` runs, the
//! verdict rows, the packages file). Reads only: nothing is written but the remote-tracking refs a fetch updates.

use std::fs;

use super::{shipped, siblings, Ci, Facts, Review};
use crate::approval::rows::{table, Row};
use crate::approval::standing;
use crate::ctx::Ctx;
use crate::gh;
use crate::git;
use crate::green::{self, Input};
use crate::profile::Profile;
use fs_tool_sys::outcome::Stop;
use fs_tool_sys::slug;

impl Facts {
    /// Reads the facts of `ctx.target.branch`.
    ///
    /// # Errors
    /// [`Stop::Red`] when the remote cannot be asked at all.
    pub fn read(ctx: &Ctx) -> Result<Facts, Stop> {
        let (dir, target) = (&ctx.target.repo_dir, &ctx.target);
        let head = git::remote_branch(ctx, dir, &target.branch)?;
        let main = git::remote_branch(ctx, dir, &target.base)?;
        let Some(sha) = head.clone() else {
            return Ok(Facts::without_branch(main));
        };
        // The objects of the head are needed for the profile and the ancestry; a failed fetch only shows below.
        let _ = git::fetch(ctx, dir, &target.branch);
        let rows = rows(ctx);
        let siblings = siblings::read(ctx, &sha, main.as_deref(), rows.as_deref().unwrap_or(&[]));
        let shipped = shipped::tag_of(ctx, &sha);
        let on_base = main
            .as_deref()
            .is_some_and(|base| git::is_ancestor(ctx, dir, &sha, base).unwrap_or(false));
        Ok(Facts {
            ci: ci(ctx, &sha),
            review: review(ctx, rows.as_ref(), &sha),
            catalog: shipped::catalog(ctx, &shipped),
            shipped,
            head,
            main,
            on_base,
            siblings,
            run: None,
        })
    }
}

/// The rows of the verdict file (`--verdict`), read as they stand; an error names what is missing.
pub(crate) fn rows(ctx: &Ctx) -> Result<Vec<Row>, String> {
    let Some(file) = &ctx.target.verdict else {
        return Err("--verdict <file> with the verdict rows".into());
    };
    fs::read_to_string(file)
        .map(|text| table(&text))
        .map_err(|e| format!("the verdict file {}: {e}", file.display()))
}

fn review(ctx: &Ctx, rows: Result<&Vec<Row>, &String>, head: &str) -> Review {
    let rows = match rows {
        Ok(rows) => rows,
        Err(needs) => return Review::Waits(needs.clone()),
    };
    match standing(rows, slug::name(&ctx.target.slug), head) {
        Ok(_) => Review::Yes,
        Err(Stop::Halt { reason, needs }) if reason == "review-no" => Review::Red(needs),
        Err(Stop::Halt { needs, .. }) => Review::Waits(needs),
        Err(Stop::Red { line }) => Review::Red(line),
    }
}

fn ci(ctx: &Ctx, head: &str) -> Ci {
    let runs = match gh::list_runs_of(ctx, &ctx.target.slug, head) {
        Ok(runs) => runs,
        Err(Stop::Red { line } | Stop::Halt { needs: line, .. }) => return Ci::Missing(line),
    };
    let profile = match Profile::load_optional(ctx, head) {
        Ok(profile) => profile,
        Err(Stop::Red { line } | Stop::Halt { needs: line, .. }) => return Ci::Missing(line),
    };
    let (required, not_applicable) = profile.as_ref().map_or((vec![], vec![]), |p| {
        (p.required.clone(), p.not_applicable.clone())
    });
    let none = std::collections::BTreeSet::new();
    let input = Input {
        slug: &ctx.target.slug,
        head,
        runs: &runs,
        tree_equal: &none,
        required: &required,
        not_applicable: &not_applicable,
        defaulted: profile.is_none(),
        only_branch: None,
        families: profile.as_ref().map_or(&[], |p| &p.os_families),
        gate: green::Gate::Land,
        tags: &none,
        own_tag: "",
    };
    match green::judge(&input) {
        Ok(_) => Ci::Green,
        Err(Stop::Red { line }) => Ci::Red(line),
        Err(Stop::Halt { reason, needs }) if reason == "ci-pending" => Ci::Running(needs),
        Err(Stop::Halt { needs, .. }) => Ci::Missing(needs),
    }
}
