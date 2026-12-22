//! Pattern: Facade (all data of one run, read from `origin/main` of the tool after a fetch: the accepted release workflows, the pinned owners, the
//! transfers, the skips, the allowed registries and the ONE security list; unreadable lists fail closed).

use fs_crate_index::library_plan::Listed;
use fs_tool_index_generator::{
    parse_accepted_workflows, parse_allowed_registries, parse_pinned_owners, parse_skips,
    parse_transfers, AcceptedWorkflow, Lists, SecurityNames,
};

use crate::git::OriginReader;

/// The security list as the generator's [`SecurityNames`]. A list that cannot be read lists EVERY name (fail closed: nobody gets a row without a pin).
#[derive(Debug)]
pub struct SecurityList(Listed);

impl SecurityNames for SecurityList {
    fn lists(&self, name: &str) -> bool {
        self.0.contains(name)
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
}

/// Fetch, then read every list. A failed fetch or an unparsable file is an error; only the security list falls back to "everything is listed".
///
/// # Errors
/// The fetch failed, or a list file is missing or invalid.
pub fn load_tool_data(origin: &OriginReader) -> Result<ToolData, String> {
    origin.refresh()?;
    let workflows =
        parse_accepted_workflows(&origin.read("data/accepted-release-workflows.toml")?)?;
    let pinned = parse_pinned_owners(&origin.read("data/crate-owners-pinned.toml")?)?;
    let transfers = parse_transfers(&origin.read("data/crate-owner-transfers.toml")?)?;
    let skips = parse_skips(&origin.read("data/crate-skip.toml")?)?;
    let allowed_registries =
        parse_allowed_registries(&origin.read("data/allowed-registries.toml")?)?;
    let security = match origin.read("data/security-list.toml") {
        Ok(text) => Listed::parse(&text, ""),
        Err(_) => Listed::parse("", ""),
    };
    let lists = Lists {
        transfers,
        skips,
        pinned,
        allowed_registries,
        ..Lists::default()
    };
    Ok(ToolData {
        lists,
        workflows,
        security: SecurityList(security),
    })
}
