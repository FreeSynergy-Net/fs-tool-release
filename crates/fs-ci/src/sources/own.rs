//! Pattern: Specification (which crates are "own": the packages of the allow list `allowed-sources.txt` of the registry repo, the one source of truth; plus one fixed exception).

use std::collections::BTreeSet;

/// The ONLY crate of ours that stays on crates.io as its one source (decision 8e, 30 Nov. 2026): `capnp-compiler` (repo fs-capnpc).
/// Index entries cannot be taken back, so the crate gets no second source in the registry `freesynergy`. A fixed small list in the code, not an option;
/// decide again with W1 step 4 (fs-capnpc). Any other own crate from crates.io stays a finding (gate 1).
const CRATES_IO_ONLY: [&str; 1] = ["capnp-compiler"];

/// Sources of crates.io (git index and sparse index).
const CRATES_IO: [&str; 2] = [
    "registry+https://github.com/rust-lang/crates.io-index",
    "sparse+https://index.crates.io/",
];

/// The own package names, read from the allow list (never guessed from a name prefix: `fs-set-times` of `cap-std` is not ours).
#[derive(Clone, Debug, Default)]
pub struct Own {
    names: BTreeSet<String>,
}

impl Own {
    /// Nobody by name (an own crate is then still found by its own git URL or by the registry `freesynergy` as source).
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    /// The packages of all active lines of an `allowed-sources.txt` (parsed by `fs-tool-allow-list`, the same parser as the pull job).
    ///
    /// # Errors
    /// The text is not a valid allow list.
    pub fn from_allow_list(text: &str) -> Result<Self, String> {
        let lines = fs_tool_allow_list::allow::parse_allow(text).map_err(|e| e.to_string())?;
        Ok(Self {
            names: lines.into_iter().flat_map(|l| l.packages).collect(),
        })
    }

    /// An own crate by name. The Blinc fork (`blinc*`) is NOT counted: its source is held by `check_blinc_lock` until it moves into the registry.
    #[must_use]
    pub fn is_name(&self, name: &str) -> bool {
        !name.starts_with("blinc") && self.names.contains(name)
    }
}

/// `capnp-compiler` from crates.io: allowed (decision 8e). Only this crate, only this source.
pub(crate) fn crates_io_exception(name: &str, source: &str) -> bool {
    CRATES_IO_ONLY.contains(&name) && CRATES_IO.iter().any(|c| source.eq_ignore_ascii_case(c))
}
