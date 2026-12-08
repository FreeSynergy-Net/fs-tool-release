//! Pattern: Strategy in a Registry – how an approval is shown is one `VerdictKind`; the run names the kind
//! (`--verdict-kind`, default `runner`) and `verify()` asks exactly that one. The one kind today is `RunnerProof`.

mod proof;
mod runner_proof;
pub mod verdict;

pub use proof::{
    known, verifiers, verify, ApprovalVerifier, Approved, Proof, VerdictKind, DEFAULT_KIND,
};
pub use runner_proof::{RunnerProof, RUNNER_DIR};
pub use verdict::{Relation, Verdict};
