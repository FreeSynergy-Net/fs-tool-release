//! Pattern: Value object – the facts of one branch the predicates look at, as plain values.

use super::{Catalog, Shipped, Sibling};
use crate::runs::RunView;

/// What the CI says about the head.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ci {
    /// Every required run of the head finished green.
    Green,
    /// A run is still going or queued; the text names it.
    Running(String),
    /// No run (or a required workflow) at the head yet, or the runs could not be read (the text says which).
    Missing(String),
    Red(String),
}

/// What the verdict rows say about the head.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Review {
    /// A standing YES row of this repo names exactly the head.
    Yes,
    /// No row yet (or no rows file); the text says what is needed.
    Waits(String),
    /// The last row for the head withdraws it.
    Red(String),
}

/// Everything the predicates may look at.
#[derive(Debug, Clone)]
pub struct Facts {
    /// The head of the branch on the remote, `None` when the branch is not there.
    pub head: Option<String>,
    /// The head of the base branch on the remote.
    pub main: Option<String>,
    /// The head is already part of the base branch (landed).
    pub on_base: bool,
    pub ci: Ci,
    pub review: Review,
    pub shipped: Shipped,
    pub catalog: Catalog,
    /// Open branches on the same base that are not landed.
    pub siblings: Vec<Sibling>,
    /// The run of the branch (BW-3), `None` when there is none: steps 1-5 then have no fact reader.
    pub run: Option<RunView>,
}

impl Facts {
    pub(super) fn without_branch(main: Option<String>) -> Facts {
        Facts {
            head: None,
            main,
            on_base: false,
            ci: Ci::Missing("the branch on the remote".into()),
            review: Review::Waits("the branch on the remote".into()),
            shipped: Shipped::NoTag,
            catalog: Catalog::Unread,
            siblings: Vec::new(),
            run: None,
        }
    }
}
