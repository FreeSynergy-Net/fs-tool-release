//! Pattern: Facade (all data of one run, read from `origin/main` of the tool after a fetch: the accepted release workflows, the pinned owners, the
//! transfers, the skips, the allowed registries and the ONE security list; unreadable lists fail closed).

use fs_tool_allow_list::Listed;
use fs_tool_index_generator::{
    parse_accepted_workflows, parse_additions_file, parse_allowed_registries, parse_former_names,
    parse_import_file, parse_pinned_owners, parse_registry_address, parse_skips, parse_transfers,
    parse_yanks_file, AcceptedWorkflow, AttestedRow, ExtraRow, FormerNames, Lists, SecurityNames,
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
    /// The former names of renamed repos (`data/former-repo-names.toml`; a missing file is an empty list: a certificate must name the current slug).
    pub former: FormerNames,
    /// The commit of the tool's `origin/main` the lists were read at.
    pub tool_commit: String,
    /// The commit of the old index the import list names.
    pub import_commit: String,
    /// The `old-index` entries of `data/expected-additions.toml`, not yet proven.
    pub extra: Vec<ExtraRow>,
    /// The `attested` entries of `data/expected-additions.toml`, not yet checked.
    pub attested: Vec<AttestedRow>,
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
    let additions = parse_additions_file(&origin.read("data/expected-additions.toml")?)?;
    if additions.source != import_commit {
        return Err(format!(
            "expected-additions.toml extends {}, crate-import.toml names {import_commit}: they must be the same commit",
            additions.source
        ));
    }
    let addresses = parse_registry_address(&origin.read("data/registry-address.toml")?)?;
    let security = match origin.read("data/security-list.toml") {
        Ok(text) => Listed::parse(&text, ""),
        Err(_) => Listed::parse("", ""),
    };
    let former = match origin.read("data/former-repo-names.toml") {
        Ok(text) => parse_former_names(&text)?,
        Err(_) => FormerNames::default(),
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
        former,
        tool_commit: origin.commit()?,
        import_commit,
        extra: additions.old_index,
        attested: additions.attested,
        extra_freeze: additions.freeze,
        registry_address: addresses.address,
    })
}
