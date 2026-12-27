//! Pattern: Strategy in a Registry – how an approval is shown is one `VerdictKind`; the run names the kind
//! (`--verdict-kind`, default `runner`) and `verify()` asks exactly that one. Three kinds: `RunnerProof` (proof of the runner,
//! up to public), `SessionVerdict` (a written, UNPROVEN statement, up to shared) and `AdvisorRows` (the reviewers' verdict
//! table with full coverage of what lands, also UNPROVEN).

mod ack;
mod advisor_rows;
pub mod carry;
mod carry_class;
mod covered;
pub mod create_main;
mod proof;
pub mod rows;
mod runner_proof;
mod session_verdict;
pub mod tag_grant;
pub mod verdict;

pub use ack::Ack;
pub(crate) use advisor_rows::standing;
pub use advisor_rows::{AdvisorRows, ROWS_KIND};
pub use proof::{
    known, reviewed, verifiers, verify, verify_publish, ApprovalVerifier, Approved, Proof,
    VerdictKind, DEFAULT_KIND,
};
pub use runner_proof::{RunnerProof, RUNNER_DIR};
pub use session_verdict::{SessionVerdict, SESSION_KIND};
pub use verdict::{Relation, Verdict};
