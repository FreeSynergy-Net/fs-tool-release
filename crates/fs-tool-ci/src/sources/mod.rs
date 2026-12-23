//! Pattern: Facade (module list of the source gates; the rules are in `lock`, `manifest` and `publish`, the command in `run`).

mod lock;
mod manifest;
mod model;
mod own;
mod publish;
mod run;

pub use model::{Finding, Gate, Kind, Mode};
pub use own::Own;
pub use publish::findings_of as publish_findings;
pub use run::{check, run, SourcesArgs};
