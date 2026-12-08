//! Pattern: Registry as data (which crates are interface crates, and which conformance kit belongs to which of their traits; one repo cannot know this about another).

use super::names::{CrateName, ItemPath, Reason};

/// The list shipped with this revision of fs-release.
pub const EMBEDDED: &str = include_str!("../../../../data/gate-contracts.toml");

/// A trait of an interface crate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContractTrait {
    pub krate: CrateName,
    pub item: ItemPath,
}

/// The conformance kit of a trait: the function an implementor calls in its tests.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kit {
    pub krate: CrateName,
    pub entry: ItemPath,
}

/// One contract; `kit: None` is debt and is listed as such.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contract {
    pub of: ContractTrait,
    pub kit: Option<Kit>,
}

/// All contracts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Contracts {
    interfaces: Vec<CrateName>,
    contracts: Vec<Contract>,
}

impl Contracts {
    /// Parses the data.
    ///
    /// # Errors
    /// Not valid TOML of the shape, or a contract of a crate that is no interface crate.
    pub fn parse(_text: &str) -> Result<Self, Reason> {
        todo!("AT-2")
    }

    /// `Some` when the crate is an interface crate (it IS the standard and need not extend one).
    #[must_use]
    pub fn interface(&self, _krate: &CrateName) -> Option<&CrateName> {
        todo!("AT-2")
    }

    /// The contract behind a trait name written in an `impl`, if it is one.
    #[must_use]
    pub fn contract(&self, _path: &ItemPath) -> Option<&Contract> {
        todo!("AT-3")
    }
}
