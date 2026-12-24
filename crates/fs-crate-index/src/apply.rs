//! Pattern: Pipeline (job 2 of the pull path: only enters; no source build code, the one cargo call is `cargo metadata --no-deps` with a fixed toolchain).

use std::path::PathBuf;

use anyhow::{ensure, Context, Result};
use semver::Version;

use crate::allow::{list_tags, parse_allow, url_of, TagInfo};
use crate::publish::{publish, PublishArgs};
use fs_tool_allow_list::form_of_ref;

/// The arguments of `apply`.
#[derive(clap::Args, Clone)]
pub struct ApplyArgs {
    #[arg(long)]
    pub allow: PathBuf,
    /// The `--out` directory of `scan`.
    #[arg(long)]
    pub dir: PathBuf,
    #[arg(long)]
    pub registry_dir: PathBuf,
    #[arg(long)]
    pub index_url: String,
    #[arg(long, default_value = "https://github.com")]
    pub source_base: String,
    /// A version the run must have entered, `<package>@<version>` (repeatable). One that is not entered (also when the plan was empty) is RED: "success" never means "nothing was entered".
    #[arg(long = "expect")]
    pub expect: Vec<String>,
    /// File the entered versions are appended to (`$GITHUB_STEP_SUMMARY` of the job); unset = the job log only.
    #[arg(long, env = "GITHUB_STEP_SUMMARY")]
    pub summary: Option<PathBuf>,
}

/// The `<package>@<version>` of `expect` that `entered` (the plan lines that were entered) does not hold. A version that is entered starts the message of `publish` with `<package> <version> `.
#[must_use]
pub fn not_entered(entered: &[String], expect: &[String]) -> Vec<String> {
    expect
        .iter()
        .filter(|e| {
            let Some((pkg, version)) = e.split_once('@') else {
                return true;
            };
            !entered
                .iter()
                .any(|m| m.starts_with(&format!("{pkg} {version} ")))
        })
        .cloned()
        .collect()
}

fn source_line(repo: &str, t: &TagInfo, commit: &str) -> String {
    format!(
        "{repo} {} commit {commit} tag-object {}",
        t.name, t.tag_object
    )
}

/// Job 2: enters the planned crates one after the other (dependency order, one commit each). Re-checks every line against the allow list and the tag.
/// No push here (the workflow pushes once).
///
/// # Errors
/// A plan line is not allowed, the tag moved between the jobs, or `publish` refuses.
pub fn apply(a: &ApplyArgs) -> Result<Vec<String>> {
    let sources = parse_allow(&std::fs::read_to_string(&a.allow).context("allow list")?)?;
    let plan = std::fs::read_to_string(a.dir.join("plan.txt")).context("plan.txt")?;
    let mut done = Vec::new();
    for line in plan.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        ensure!(f.len() == 7, "bad plan line `{line}`");
        let (repo, tag, tag_obj, commit, pkg, version, file) =
            (f[0], f[1], f[2], f[3], f[4], f[5], f[6]);
        let s = sources
            .iter()
            .find(|s| {
                s.repo == repo
                    && s.packages.iter().any(|p| p == pkg)
                    && Version::parse(version)
                        .is_ok_and(|v| s.until.as_ref().is_none_or(|u| v <= *u))
            })
            .with_context(|| format!("`{repo}` / `{pkg}` is not on the allow list"))?;
        let form = form_of_ref(&format!("refs/tags/{tag}"))?;
        ensure!(
            form.version == version,
            "tag {tag} is not version {version}"
        );
        ensure!(
            form.krate.as_deref().is_none_or(|k| k == pkg),
            "tag {tag} releases the crate `{}`, not `{pkg}`",
            form.krate.as_deref().unwrap_or_default()
        );
        ensure!(
            Version::parse(version)? >= s.from,
            "{tag} is older than the first version of the allow list"
        );
        ensure!(
            file == format!("{pkg}-{version}.crate"),
            "unexpected file name `{file}`"
        );
        // the name inside the `.crate` is the word of the (untrusted) job `package`: it must be the package of the plan line, which is on the allow list
        let inner = reg_index::metadata_from_crate(&a.index_url, a.dir.join(file))
            .with_context(|| format!("reading `{file}`"))?;
        ensure!(
            inner.name == pkg,
            "`{file}` contains the crate `{}`, but the plan line (and the allow list) say `{pkg}`: nothing is entered",
            inner.name
        );
        let now = list_tags(&url_of(&a.source_base, repo))?
            .into_iter()
            .find(|t| t.name == tag)
            .with_context(|| format!("tag {tag} of {repo} is gone"))?;
        ensure!(
            now.tag_object == tag_obj && now.commit.as_deref() == Some(commit),
            "tag {tag} of {repo} moved between the jobs"
        );
        let msg = publish(&PublishArgs {
            git_ref: format!("refs/tags/{tag}"),
            crate_file: a.dir.join(file),
            registry_dir: a.registry_dir.clone(),
            index_url: a.index_url.clone(),
            upload: "crates/{crate}".into(),
            source: source_line(repo, &now, commit),
        })?;
        done.push(msg);
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::not_entered;

    fn entered() -> Vec<String> {
        vec!["fs-interfaces 0.7.14 cksum ab -> crates/fs-interfaces-0.7.14.crate".into()]
    }

    #[test]
    fn an_expected_version_that_was_not_entered_is_named() {
        let want = vec![
            "fs-interfaces@0.7.15".to_owned(),
            "fs-interfaces@0.7.14".to_owned(),
        ];
        assert_eq!(not_entered(&entered(), &want), vec!["fs-interfaces@0.7.15"]);
    }

    #[test]
    fn an_empty_run_enters_nothing_and_every_expectation_is_missing() {
        assert_eq!(not_entered(&[], &["a@1.0.0".to_owned()]), vec!["a@1.0.0"]);
        assert_eq!(not_entered(&[], &[]), Vec::<String>::new());
    }

    #[test]
    fn a_version_prefix_is_not_a_match() {
        assert_eq!(
            not_entered(&entered(), &["fs-interfaces@0.7.1".to_owned()]),
            vec!["fs-interfaces@0.7.1"]
        );
    }
}
