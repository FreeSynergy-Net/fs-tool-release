//! Pattern: Strategy in a Registry – the `ApprovalVerifier` trait, the proof it returns and the named kinds of verdict.
//! A run names ONE kind and only that one is asked: there is no fallback from one kind to another, in no direction.

use fs_kernel_registry::{Keyed, Registry};

use crate::approval::{RunnerProof, SessionVerdict};
use crate::ctx::Ctx;
use crate::meta::Reach;
use crate::outcome::Stop;

/// The kind a run uses when the caller names none (`--verdict-kind`).
pub const DEFAULT_KIND: &str = "runner";

/// What an accepted approval says: the commit the review named, the runner run that reviewed it (a kind without a run puts
/// its own word there), and whether that commit is only tree-equal to the head (a rebuilt commit with identical content).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proof {
    /// The commit named in the first line of the verdict (`JA am <sha>`).
    pub approved: String,
    pub run_id: String,
    /// True when `approved` is not the head but has exactly the same tree.
    pub tree_equal: bool,
}

impl Proof {
    /// The line printed in the evidence block when the approval is for another commit with the same tree.
    #[must_use]
    pub fn tree_equal_line(&self, head: &str) -> Option<String> {
        self.tree_equal
            .then(|| format!("tree-equal: {} \u{2261} {head}", self.approved))
    }
}

/// Pattern: Strategy – one way an approval is shown.
pub trait ApprovalVerifier {
    /// # Errors
    /// [`Stop::Halt`] when something is missing that somebody has to supply, [`Stop::Red`] when the proof is wrong.
    fn check(&self, ctx: &Ctx, head: &str) -> Result<Proof, Stop>;
}

/// Pattern: Strategy in a Registry – a named kind of verdict: a verifier the registry finds by `key()`, the word of the kind.
pub trait VerdictKind: ApprovalVerifier + Keyed {
    /// The furthest reach this kind is EVER accepted for, whatever the data says (the floor in code).
    fn reach_floor(&self) -> Reach;

    /// [`ApprovalVerifier::check`] together with the content-address of the statement that was read, for a kind that has
    /// one (a git blob id). Both come from ONE reading.
    ///
    /// # Errors
    /// As [`ApprovalVerifier::check`].
    fn shown(&self, ctx: &Ctx, head: &str) -> Result<(Proof, Option<String>), Stop> {
        Ok((self.check(ctx, head)?, None))
    }

    /// What a reader of a DONE line must be told about this kind, for a kind that proves less than its JA suggests.
    /// Only text: no check reads it.
    fn caveat(&self) -> Option<&'static str> {
        None
    }
}

impl Keyed for RunnerProof {
    fn key(&self) -> &'static str {
        DEFAULT_KIND
    }
}

impl VerdictKind for RunnerProof {
    fn reach_floor(&self) -> Reach {
        Reach::Public
    }
}

/// An approval together with the kind that showed it. Kind and floor are read from the object that was asked, never from
/// what the object returns or the verdict file says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Approved {
    pub kind: String,
    pub floor: Reach,
    pub proof: Proof,
    /// The blob id of the statement, see [`VerdictKind::shown`].
    pub statement: Option<String>,
    /// See [`VerdictKind::caveat`].
    pub caveat: Option<&'static str>,
}

impl Approved {
    /// What every record says about the approval, in this order: `proof` (the kind) and, for a kind that has one,
    /// `statement`. The audit line, the run log and the report all take it from here.
    #[must_use]
    pub fn record(&self) -> Vec<(&'static str, &str)> {
        std::iter::once(("proof", self.kind.as_str()))
            .chain(self.statement.as_deref().map(|s| ("statement", s)))
            .collect()
    }
}

/// The kinds of verdict there are, by key. A new kind is another object here, nothing else changes.
#[must_use]
pub fn verifiers() -> Registry<dyn VerdictKind> {
    let all: [Box<dyn VerdictKind>; 2] = [Box::new(RunnerProof), Box::new(SessionVerdict)];
    let mut kinds: Registry<dyn VerdictKind> = Registry::new();
    for kind in all {
        // A refused key (empty or taken) leaves that object out; nothing is ever replaced.
        let _ = kinds.register(kind);
    }
    kinds
}

fn unknown(kinds: &Registry<dyn VerdictKind>, key: &str) -> Stop {
    Stop::red(format!(
        "unknown verdict kind `{key}`: use one of {}",
        kinds.keys().collect::<Vec<_>>().join(", ")
    ))
}

/// Asked before anything runs: a run that names a kind nobody has does nothing at all.
///
/// # Errors
/// [`Stop::Red`] for an unknown kind.
pub fn known(key: &str) -> Result<(), Stop> {
    let kinds = verifiers();
    match kinds.get(key) {
        Some(_) => Ok(()),
        None => Err(unknown(&kinds, key)),
    }
}

/// Checks the approval of `head` with the ONE kind the run names.
///
/// # Errors
/// [`Stop::Red`] for an unknown kind, otherwise what that kind says.
pub fn verify(ctx: &Ctx, head: &str) -> Result<Approved, Stop> {
    let kinds = verifiers();
    let Some(kind) = kinds.get(&ctx.verdict_kind) else {
        return Err(unknown(&kinds, &ctx.verdict_kind));
    };
    let (proof, statement) = kind.shown(ctx, head)?;
    Ok(Approved {
        kind: kind.key().to_string(),
        floor: kind.reach_floor(),
        proof,
        statement,
        caveat: kind.caveat(),
    })
}
