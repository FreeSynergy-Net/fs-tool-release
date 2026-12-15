//! Pattern: Strategy + port (what the check asks the outside world: the catalog of building blocks and a view of the repo; tests use fakes).

/// The three kinds of a module (ADR 0101): 1 `standard`, 2 `toolkit`, 3 `component`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Standard,
    Toolkit,
    Component,
}

impl Kind {
    #[must_use]
    pub fn parse(word: &str) -> Option<Kind> {
        match word {
            "standard" => Some(Kind::Standard),
            "toolkit" => Some(Kind::Toolkit),
            "component" => Some(Kind::Component),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Standard => "standard",
            Kind::Toolkit => "toolkit",
            Kind::Component => "component",
        }
    }
}

/// A module as the catalog knows it at the pinned state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleInfo {
    pub kind: Kind,
    /// The tags of the module repo (versions without `v`).
    pub tags: Vec<String>,
    /// Word lists the module provides.
    pub words: Vec<String>,
    /// Preset sets of its rule set (empty when it has none).
    pub presets: Vec<String>,
}

/// Where the code of something that is linked into a standalone program comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleSource {
    /// The git repo.
    pub repo: String,
    /// The crate in it (a valid cargo package name).
    pub crate_name: String,
    /// The version whose tag is named; for a module the blueprint says it, so this is only set for the host.
    pub version: Option<String>,
}

/// A bundle (a toolkit as a whole) as the catalog knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundleInfo {
    pub parts: Vec<String>,
    pub tags: Vec<String>,
    pub presets: Vec<String>,
}

/// Which building blocks exist (fs-types kits and basic types, modules, bundles, skeleton versions, capabilities). Standard: lists built in per
/// skeleton version, compared with the pinned tags; a fake in the tests.
pub trait KitCatalog {
    fn skeleton_known(&self, version: &str) -> bool;
    /// Parts of the skeleton that do not exist yet in this version (reported, never silently left out).
    fn skeleton_pending(&self, version: &str) -> Vec<String>;
    fn capability_known(&self, key: &str) -> bool;
    /// True when the catalog records the contract `key` of fs-interfaces at the level `version` (`major.minor`).
    fn contract_known(&self, key: &str, version: &str) -> bool;
    fn module(&self, name: &str) -> Option<ModuleInfo>;
    /// True when the module has the tag `version`. Standard: the list of [`KitCatalog::module`].
    fn module_tagged(&self, name: &str, version: &str) -> bool {
        self.module(name)
            .is_some_and(|m| m.tags.iter().any(|t| t == version))
    }
    /// The source of a module that can be linked into a standalone program (`repo` and `crate` of the catalog). Standard: none.
    fn module_source(&self, _name: &str) -> Option<ModuleSource> {
        None
    }
    /// The source of the host of a standalone program. Standard: none.
    fn linked_host(&self) -> Option<ModuleSource> {
        None
    }
    fn bundle(&self, name: &str) -> Option<BundleInfo>;
    fn kit_known(&self, name: &str) -> bool;
    fn basic_known(&self, name: &str) -> bool;
}

/// What the check needs to see of the repo and of the talk records (paths are relative, with `/`).
pub trait RepoView {
    fn exists(&self, path: &str) -> bool;
    /// True when the path (a file, or a folder with an end slash) is or contains a generated file.
    fn covers_generated(&self, path: &str) -> bool;
    /// Hand-written files under `crates/` without generator head, not a seed, not in `tests/`.
    fn unowned_files(&self) -> Vec<String>;
    /// Every `main.rs` of the repo: the entry point is purely generated (user decision 45), so no exception may cover one.
    fn main_files(&self) -> Vec<String>;
    /// The content of a file of the repo (text), or `None` when it is not there. The drift check reads the generated files and the seeds with it.
    fn read(&self, path: &str) -> Option<String>;
    /// The talk record of an exception (a path in the documentation repo).
    fn talk_exists(&self, path: &str) -> bool;
    /// The workflow files of the repo (`.github/workflows/*.yml`, `*.yaml`), as repo paths. Standard: none.
    fn workflow_files(&self) -> Vec<String> {
        Vec::new()
    }
    /// Where the check asks other repos whether a file exists at a commit. Standard: nowhere (the check that needs it is then not run).
    fn remote_files(&self) -> Option<&dyn crate::remote_file::RemoteFiles> {
        None
    }
}
