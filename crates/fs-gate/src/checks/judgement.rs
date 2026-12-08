//! Pattern: Specification (is a name a fact an object states about itself, or a policy answer another party acts on).
//!
//! The rule of the checks `bare-primitive`, `one-decision-place` and `decision-shape` ("not every operator is bad", 08.12.2026):
//! NEVER flagged: a fact question an object answers about itself (`is_empty`, `contains`, `is_expired`, `==`, `<`); comparisons
//! and arithmetic; a match over a small closed set in exactly one place; values without a meaning of their own (length, index).
//! FLAGGED: a policy or permission answer another party acts on (`may_*`, `can_*`, `allows`, `allowed: bool`, `human_only: bool`);
//! the same distinction over a kind in two or more places; a set that can grow (a reviewer's reading, syntax cannot see it).
//! UNSURE: report only, with an allow entry in the profile and one line of reason, decided by an Opus reviewer, never silently.

use syn::{FnArg, GenericArgument, PathArguments, ReturnType, Signature, Type};

/// A name that is the word itself or the word and more after `_` (`can_edit` is `can`, `cancel` is not).
fn word(name: &str, words: &[&str]) -> bool {
    words.iter().any(|w| {
        name.strip_prefix(w)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('_'))
    })
}

/// A name that answers "may this happen".
pub(super) fn is_policy(name: &str) -> bool {
    word(
        name,
        &[
            "may",
            "can",
            "allows",
            "allowed",
            "is_allowed",
            "decide",
            "decides",
            "human_only",
        ],
    )
}

/// The type is `bool`, or a `Result` of it.
pub(super) fn is_bool(ty: &Type) -> bool {
    let Type::Path(p) = ty else { return false };
    p.path.segments.last().is_some_and(|s| {
        s.ident == "bool"
            || (s.ident == "Result"
                && matches!(&s.arguments, PathArguments::AngleBracketed(a)
                    if matches!(a.args.first(), Some(GenericArgument::Type(t)) if is_bool(t))))
    })
}

pub(super) fn answers_bool(sig: &Signature) -> bool {
    matches!(&sig.output, ReturnType::Type(_, ty) if is_bool(ty))
}

/// A question an object answers about itself: takes `self`, answers `bool`, and is named as a fact.
pub(super) fn is_fact(sig: &Signature) -> bool {
    let name = sig.ident.to_string();
    matches!(sig.inputs.first(), Some(FnArg::Receiver(_)))
        && answers_bool(sig)
        && !is_policy(&name)
        && word(
            &name,
            &[
                "is",
                "has",
                "contains",
                "eq",
                "ne",
                "lt",
                "le",
                "gt",
                "ge",
                "knows",
                "holds",
                "includes",
                "covers",
                "admits",
                "matches",
                "starts_with",
                "ends_with",
            ],
        )
}
