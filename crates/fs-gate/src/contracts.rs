//! Pattern: Registry as data (which crates are interface crates, and which conformance kit belongs to which of their traits; one repo cannot know this about another).

use serde::Deserialize;

use crate::names::{CrateName, ItemPath, Reason};

/// The list shipped with this revision (never taken from the repo under inspection).
pub const EMBEDDED: &str = include_str!("../../../data/gate-contracts.toml");

/// A trait of an interface crate; identity is crate + trait name (re-exports make module paths unreliable).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContractTrait {
    pub krate: CrateName,
    pub item: ItemPath,
}

/// The conformance kit of a trait: the function or macro an implementor calls in its tests.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kit {
    pub krate: CrateName,
    pub entry: ItemPath,
}

impl Kit {
    /// The last name of the entry.
    #[must_use]
    pub fn called(&self) -> &str {
        self.entry.0.rsplit("::").next().unwrap_or(&self.entry.0)
    }
}

/// One contract with its kit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contract {
    pub of: ContractTrait,
    pub kit: Kit,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Data {
    #[serde(default)]
    interfaces: Vec<String>,
    #[serde(default)]
    contract: Vec<Row>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    #[serde(rename = "crate")]
    krate: String,
    #[serde(rename = "trait")]
    name: String,
    kit: KitRow,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KitRow {
    #[serde(rename = "crate")]
    krate: String,
    entry: String,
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
    pub fn parse(text: &str) -> Result<Self, Reason> {
        let data: Data = toml::from_str(text).map_err(|e| Reason(format!("contracts: {e}")))?;
        let mut all = Self {
            interfaces: data.interfaces.into_iter().map(CrateName).collect(),
            contracts: Vec::new(),
        };
        for row in data.contract {
            let krate = CrateName(row.krate);
            if all.interface(&krate.normal()).is_none() {
                return Err(Reason(format!(
                    "contracts: {} is no interface crate",
                    krate.0
                )));
            }
            all.contracts.push(Contract {
                of: ContractTrait {
                    krate,
                    item: ItemPath(row.name),
                },
                kit: Kit {
                    krate: CrateName(row.kit.krate),
                    entry: ItemPath(row.kit.entry),
                },
            });
        }
        Ok(all)
    }

    /// `Some` when the package is an interface crate (it IS the standard and need not extend one).
    #[must_use]
    pub fn interface(&self, package: &str) -> Option<&CrateName> {
        let wanted = package.replace('-', "_");
        self.interfaces.iter().find(|i| i.normal() == wanted)
    }

    /// `Some` when the crate holds a conformance kit.
    #[must_use]
    pub fn kit_crate(&self, krate: &CrateName) -> Option<&Kit> {
        self.contracts
            .iter()
            .map(|c| &c.kit)
            .find(|k| k.krate.normal() == krate.normal())
    }

    /// The kits of a trait (none: debt).
    #[must_use]
    pub fn kits(&self, package: &str, name: &str) -> Vec<&Contract> {
        let wanted = package.replace('-', "_");
        self.contracts
            .iter()
            .filter(|c| {
                c.of.krate.normal() == wanted && c.of.item.0.rsplit("::").next() == Some(name)
            })
            .collect()
    }
}
