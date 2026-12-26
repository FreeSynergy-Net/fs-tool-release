//! Pattern: Facade (one run of the index generator: the lists from origin/main, the releases of the org with their attestations, the imported old
//! versions from a crate folder, all joined into one report; no file is written and nothing is deployed here).

use std::collections::BTreeMap;
use std::path::Path;

use fs_tool_index_generator::{
    combine, generate, generate_imports, CrateDir, Release, Releases, Report, Row,
};

use crate::collect_error::CollectError;
use crate::download::GhDownloader;
use crate::gh::Gh;
use crate::gh_attestations::GhAttestations;
use crate::git::OriginReader;
use crate::releases::{GhReleases, Refusal};
use crate::tool_data::load_tool_data;
use crate::write_index::RunError;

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
        .collect(&downloader)
        .map_err(|why| match why {
            CollectError::CouldNotAsk(w) => RunError::CouldNotAsk(w),
            CollectError::Red(w) => RunError::Red(w),
        })?;
    let attest = GhAttestations::new(gh.clone(), &collected.downloads, data.workflows.clone());
    let attested = generate(
        &Fixed(collected.releases),
        &attest,
        &collected.downloads,
        &data.security,
        &data.lists,
        previous,
    );
    let imported = generate_imports(&data.lists.imports, &crate_files, &data.lists, previous);
    Ok(IndexRun {
        report: combine(attested, imported),
        refusals: collected.refusals,
        tool_commit: data.tool_commit,
        import_commit: data.import_commit,
        registry_address: data.registry_address,
    })
}
