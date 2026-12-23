//! Pattern: Specification (a gate is a rule over a checkout; each rule returns its findings, the caller combines them). Types and the notion "own crate" of the source gates.

/// The git index of the registry `freesynergy` as it stands in `registry+<URL>` of a lock (without `.git` and a closing slash).
pub const REGISTRY: &str = "https://github.com/freesynergy-net/fs-crates";

/// Which rule found something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gate {
    /// One version and one source per own crate; the source is the registry `freesynergy`.
    Lock,
    /// A library has no git dependency on an own repo (also none in build-dependencies).
    GitDep,
    /// No committed `[patch]`, `[replace]`, `paths` or `path =` onto a neighbour repo.
    Patch,
    /// Every publishable package has `publish = ["freesynergy"]` (library only).
    Publish,
}

impl Gate {
    /// Name in the output.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Gate::Lock => "lock-sources",
            Gate::GitDep => "no-git-dep",
            Gate::Patch => "no-patch",
            Gate::Publish => "publish-field",
        }
    }
}

/// One finding: the gate, the file (relative to the checkout) and the reason.
#[derive(Clone, Debug)]
pub struct Finding {
    pub gate: Gate,
    pub file: String,
    pub message: String,
}

impl Finding {
    pub(crate) fn new(gate: Gate, file: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            gate,
            file: file.into(),
            message: message.into(),
        }
    }
}

/// A library has no end-product rule (git dependencies are checked); a program is an end product with a lock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Library,
    Program,
}

impl Kind {
    /// `library` or `program`.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "library" => Some(Self::Library),
            "program" => Some(Self::Program),
            _ => None,
        }
    }
}

/// `off` prints nothing, `warn` prints and stays green (default: the gates are not sharp yet), `block` makes a finding red.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Off,
    Warn,
    Block,
}

impl Mode {
    /// `off`, `warn` or `block`.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "off" => Some(Self::Off),
            "warn" => Some(Self::Warn),
            "block" => Some(Self::Block),
            _ => None,
        }
    }
}

/// A git URL of one of our repos (`github.com/FreeSynergy-Net/...` or the old org `github.com/FreeSynergy/...`).
pub(crate) fn is_own_url(url: &str) -> bool {
    url.to_ascii_lowercase().contains("github.com/freesynergy")
}

/// A git dependency of the Blinc fork: exempt from the git gate (see above).
pub(crate) fn is_blinc(name: &str) -> bool {
    name.starts_with("blinc")
}

/// The normal form of a registry URL of a lock (`registry+` or `sparse+` stripped by the caller).
pub(crate) fn norm_registry(url: &str) -> String {
    url.trim_end_matches('/')
        .trim_end_matches(".git")
        .to_ascii_lowercase()
}
