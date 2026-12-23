//! Pattern: Specification (module list of the gate `english-names`: a name is German when a stem of the glossary equals one of its tokens; one object per checked kind of name behind the trait `NameKind`; the old German stock is a baseline list that may only shrink).
//!
//! `fs-release check-english-names [DIR]` is the gate; `--write-baseline` regenerates the baseline (the documented command, see `docs/usage.md`).
//! The glossary, the allow list and the baseline are DATA files in `data/` (no word list in code).

mod baseline;
mod flow_kinds;
mod kinds;
mod run;
mod toml_flow;
mod words;

pub use baseline::{declared_kinds, Finding, Report};
pub use flow_kinds::{CaseLabels, ScriptLiterals, Subfields, WithKeys};
pub use kinds::{
    all_kinds, CallTargets, FileNames, InputKeys, Name, NameKind, RustIdents, StepIds,
};
pub use run::{check, compare_lists, run, EnglishNamesArgs, RatchetVerdict};
pub use words::{tokens, Allow, Data, Glossary};
