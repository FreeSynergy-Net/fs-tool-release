//! Pattern: Facade (one run of the index generator: the lists from origin/main, the releases of the org with their attestations, the imported old
//! versions from a crate folder, all joined into one report; no file is written and nothing is deployed here).

use std::collections::BTreeMap;
use std::path::Path;

use fs_tool_index_generator::{
    check_attested, check_attested_origin, combine, generate, generate_imports, version_gaps,
    Release, Releases, Report, Row,
};

use crate::collect_error::CollectError;
use crate::download::GhDownloader;
use crate::gh::Gh;
use crate::gh_attestations::GhAttestations;
use crate::git::OriginReader;
use crate::old_index_history::GitOldIndex;
use crate::releases::{GhReleases, Refusal};
use crate::tool_data::{load_tool_data, ToolData};
use crate::write_index::RunError;

/// How many collected refusals the red line of the expected additions names.
const SHOWN_REFUSALS: usize = 100;

/// The releases of one run, as the generator reads them.
struct Fixed(Vec<Release>);

impl Releases for Fixed {
    fn all(&self) -> Vec<Release> {
        self.0.clone()
    }
}

/// The result of one run: the joined report and the releases or assets that were left out before the generator saw them.
#[derive(Debug, Default)]
pub struct IndexRun {
    /// Index files, red repos and first appearances, imports included.
    pub report: Report,
    /// Releases and assets the collection refused, with the reason.
    pub refusals: Vec<Refusal>,
    /// The commit of the tool's `origin/main` the lists were read at.
    pub tool_commit: String,
    /// The commit of the old index the import list names.
    pub import_commit: String,
    /// The address of the generated index, from the data file of `origin/main`.
    pub registry_address: String,
}

/// One run: `origin` is the tool checkout (its `origin/main` holds the lists), `import_dir` the checkout of the old index with the crate files of
/// the imported versions, `scratch` a private folder for the downloads, `previous` the rows of the last deployed index (nothing in it may change).
///
/// # Errors
/// The lists cannot be read, or the GitHub collection fails (no partial index: any API failure fails the run).
pub fn generate_index(
    origin: &OriginReader,
    gh: &Gh,
    scratch: &Path,
    import_dir: &Path,
    previous: &BTreeMap<(String, String), Row>,
) -> Result<IndexRun, RunError> {
    let mut data = load_tool_data(origin)?;
    // The extra rows are proven against the old index, then they are plain imports (the `.crate` bytes are recomputed there, the combine rule covers them).
    let extra = crate::extra::proven_extras(&data, origin.git_path(), import_dir)?;
    data.lists.imports.extend(extra);
    let crate_files =
        crate::extra::ExtraCrateFiles::new(origin.git_path(), import_dir, data.extra.clone());
    let downloader = GhDownloader::new(gh.clone(), scratch);
    let collected = GhReleases::new(gh.clone(), data.workflows.clone())
        .with_former(data.former.clone())
        .collect(&downloader)
        .map_err(|why| match why {
            CollectError::CouldNotAsk(w) => RunError::CouldNotAsk(w),
            CollectError::Red(w) => RunError::Red(w),
        })?;
    let attest = GhAttestations::new(gh.clone(), &collected.downloads, data.workflows.clone())
        .with_former(data.former.clone());
    let collected_releases = collected.releases.clone();
    let shipped = collected.shipped.clone();
    let attested = generate(
        &Fixed(collected.releases),
        &attest,
        &collected.downloads,
        &data.security,
        &data.lists,
        previous,
    );
    // The attested additions are checked against what was produced: exactly their tag and commit, never a name alone.
    refuse_attested(
        &data,
        &collected_releases,
        &attested,
        &GitOldIndex::new(origin.git_path(), import_dir),
        &collected.refusals,
    )?;
    let imported = generate_imports(&data.lists.imports, &crate_files, &data.lists, previous);
    let report = combine(attested, imported);
    // A version may not be missing BELOW one that is in the index (registry 0.2.0 before 0.3.0): one red run names all of them.
    let gaps = version_gaps(&shipped, &data.lists, &report);
    if !gaps.is_empty() {
        return Err(RunError::Red(format!(
            "version gaps: {}",
            gaps.iter()
                .map(|((name, version), why)| format!("{name} {version}: {why}"))
                .collect::<Vec<_>>()
                .join("; ")
        )));
    }
    Ok(IndexRun {
        report,
        refusals: collected.refusals,
        tool_commit: data.tool_commit,
        import_commit: data.import_commit,
        registry_address: data.registry_address,
    })
}

/// A text of a foreign name or message made safe for the log: no control character (a line break folds to a space) and no `::` (a workflow
/// command of the runner starts with it).
fn clean(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .replace("::", ": ")
}

/// The refusals of the attested entries of the expected-additions list: not produced from exactly their release, in the import list, or already in the
/// old index at the freeze point. One red run names all of them.
fn refuse_attested(
    data: &ToolData,
    releases: &[Release],
    attested: &Report,
    history: &GitOldIndex,
    refusals: &[Refusal],
) -> Result<(), RunError> {
    let mut lines = Vec::new();
    let mut take = |checked: Result<(), BTreeMap<(String, String), String>>| {
        if let Err(refused) = checked {
            lines.extend(
                refused
                    .iter()
                    .map(|((name, version), why)| format!("{name} {version}: {why}")),
            );
        }
    };
    take(check_attested_origin(&data.attested, releases, attested));
    take(check_attested(
        &data.attested,
        &data.extra_freeze,
        &data.lists.imports,
        history,
    ));
    if lines.is_empty() {
        Ok(())
    } else {
        // the floors that refused a release name their reason here: without it the red line says only that no row was generated
        let why: Vec<String> = refusals
            .iter()
            .take(SHOWN_REFUSALS)
            .map(|r| clean(&format!("refused: {} {}: {}", r.repo, r.tag, r.what)))
            .chain(
                attested
                    .red
                    .iter()
                    .take(SHOWN_REFUSALS)
                    .map(|(repo, why)| clean(&format!("red: {repo}: {why}"))),
            )
            .collect();
        Err(RunError::Red(format!(
            "the expected additions are refused: {}{}{}",
            lines.join("; "),
            if why.is_empty() { "" } else { " | " },
            why.join(" | ")
        )))
    }
}
