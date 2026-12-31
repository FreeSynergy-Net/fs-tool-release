//! Pattern: Specification (one predicate over the tracked root files: which mode is this repo in? The answer is exact, nothing in between is guessed).

/// The mode of a repo, by its tracked root files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// A root program.toml and none of Cargo.toml, scaffold.toml, commands.toml: the program data mode.
    ProgramData,
    /// No root program.toml: another mode decides (Cargo, scaffold, module sheet, docs only).
    NotProgram,
    /// A root program.toml beside a Cargo.toml, a scaffold.toml or a commands.toml: neither clean program data nor the other thing, refused (see [`beside`]).
    Unknown,
}

impl Mode {
    /// The word printed for the mode (`gates.sh` reads it).
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::ProgramData => "program-data",
            Self::NotProgram => "not-program",
            Self::Unknown => "unknown",
        }
    }
}

/// The root files that may not stand beside program.toml, in the order they are named.
const BESIDE: [&str; 3] = ["Cargo.toml", "scaffold.toml", "commands.toml"];

/// The root files of `files` that stand beside a program.toml and make the mode unknown.
#[must_use]
pub fn beside(files: &[String]) -> Vec<&'static str> {
    BESIDE
        .into_iter()
        .filter(|name| files.iter().any(|f| f == name))
        .collect()
}

/// The mode of the repo whose tracked files are `files` (paths relative to the root, with `/`).
///
/// A tree that is neither clean program data nor free of a program.toml is refused (`Unknown`), never taken for another mode: a root Cargo.toml beside program.toml ends red with its own named finding.
#[must_use]
pub fn detect(files: &[String]) -> Mode {
    if !files.iter().any(|f| f == "program.toml") {
        return Mode::NotProgram;
    }
    if beside(files).is_empty() {
        Mode::ProgramData
    } else {
        Mode::Unknown
    }
}
