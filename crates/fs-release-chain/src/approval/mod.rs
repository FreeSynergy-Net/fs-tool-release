//! Pattern: Strategy in a Registry – how an approval is shown is one `VerdictKind`; the run names the kind
//! (`--verdict-kind`, default `runner`) and `verify()` asks exactly that one. Two kinds: `RunnerProof` (proof of the runner,
//! up to public) and `SessionVerdict` (a written, UNPROVEN statement, up to shared).

mod proof;
mod runner_proof;
mod session_verdict;
pub mod verdict;

pub use proof::{
    known, verifiers, verify, ApprovalVerifier, Approved, Proof, VerdictKind, DEFAULT_KIND,
};
pub use runner_proof::{RunnerProof, RUNNER_DIR};
pub use session_verdict::{SessionVerdict, SESSION_KIND};
pub use verdict::{Relation, Verdict};
