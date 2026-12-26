//! Pattern: Facade (all data of one run, read from `origin/main` of the tool after a fetch: the accepted release workflows, the pinned owners, the
//! transfers, the skips, the allowed registries and the ONE security list; unreadable lists fail closed).

use fs_tool_allow_list::Listed;
use fs_tool_index_generator::{
    parse_accepted_workflows, parse_allowed_registries, parse_extra_file, parse_import_file,
    parse_pinned_owners, parse_registry_address, parse_skips, parse_transfers, parse_yanks_file,
    AcceptedWorkflow, ExtraRow, Lists, SecurityNames,
};

use crate::git::OriginReader;

/// The security list as the generator's [`SecurityNames`]. A list that cannot be read lists EVERY name (fail closed: nobody gets a row without a pin).
#[derive(Debug)]
pub struct SecurityList(Listed);

impl SecurityNames for SecurityList {
    fn lists(&self, name: &str, repo_slug: &str) -> bool {
        self.0
            .contains_in(name, repo_slug.rsplit('/').next().unwrap_or(repo_slug))
    }
}

/// Everything one run reads.
#[derive(Debug)]
pub struct ToolData {
    /// The data lists for the generator.
    pub lists: Lists,
    /// The tool releases whose `release.yml` may sign.
    pub workflows: Vec<AcceptedWorkflow>,
    /// The security names.
    pub security: SecurityList,
    /// The commit of the tool's `origin/main` the lists were read at.
    pub tool_commit: String,
    /// The commit of the old index the import list names.
    pub import_commit: String,
    /// The extra import rows (`data/crate-import-extra.toml`), not yet proven.
    pub extra: Vec<ExtraRow>,
    /// The freeze point of the old index: the upper bound of every extra row's index commit.
    pub extra_freeze: String,
    /// The address the generated index is served at (`data/registry-address.toml`).
    pub registry_address: String,
}

/// Fetch, then read every list. A failed fetch or an unparsable file is an error; only the security list falls back to "everything is listed".
///
/// # Errors
/// The fetch failed, or a list file is missing or invalid.
pub fn load_tool_data(origin: &OriginReader) -> Result<ToolData, String> {
    let origin = origin.refresh()?;
    let workflows =
        parse_accepted_workflows(&origin.read("data/accepted-release-workflows.toml")?)?;
    let pinned = parse_pinned_owners(&origin.read("data/crate-owners-pinned.toml")?)?;
    let transfers = parse_transfers(&origin.read("data/crate-owner-transfers.toml")?)?;
    let skips = parse_skips(&origin.read("data/crate-skip.toml")?)?;
    let allowed_registries =
        parse_allowed_registries(&origin.read("data/allowed-registries.toml")?)?;
    let (yanks_commit, yanks) = parse_yanks_file(&origin.read("data/crate-yanks.toml")?)?;
    let (import_commit, imports) = parse_import_file(&origin.read("data/crate-import.toml")?)?;
    if yanks_commit != import_commit {
        return Err(format!(
            "crate-yanks.toml names {yanks_commit}, crate-import.toml {import_commit}"
        ));
    }
    let (extra_source, extra_freeze, extra) =
        parse_extra_file(&origin.read("data/crate-import-extra.toml")?)?;
    if extra_source != import_commit {
        return Err(format!(
            "crate-import-extra.toml extends {extra_source}, crate-import.toml names {import_commit}: they must be the same commit"
        ));
    }
    let addresses = parse_registry_address(&origin.read("data/registry-address.toml")?)?;
    let security = match origin.read("data/security-list.toml") {
        Ok(text) => Listed::parse(&text, ""),
        Err(_) => Listed::parse("", ""),
    };
    let lists = Lists {
        own_registries: addresses.own_registries(),
        transfers,
        skips,
        pinned,
        allowed_registries,
        yanks,
        imports,
    };
    Ok(ToolData {
        lists,
        workflows,
        security: SecurityList(security),
        tool_commit: origin.commit()?,
        import_commit,
        extra,
        extra_freeze,
        registry_address: addresses.address,
    })
}
