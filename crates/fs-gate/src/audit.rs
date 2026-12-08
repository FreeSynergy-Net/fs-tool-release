//! Pattern: Collecting Parameter (one run: each check is asked to look, the audit keeps what it saw and judges it by profile and stock).

use std::cell::RefCell;

use crate::check::{Check, Inspection, Means};
use crate::finding::Finding;
use crate::names::Reason;
use crate::profile::{Profile, Weight};
use crate::report::{Entry, Outcome, Report};
use crate::stock::{Stock, Taken};
use crate::subject::Repo;

/// The result of one check. Closed set, mapped to the runner in one place (the adapter in fs-release).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Judged {
    Clean,
    Noted(usize),
    Red(String),
    Skipped(Reason),
    NotTaken(usize),
}

/// One run over one repo. Profile and stock are chosen by whoever starts the run.
pub struct Audit<'a> {
    repo: &'a Repo,
    profile: &'a Profile,
    stock: &'a Stock,
    report: RefCell<Report>,
}

impl<'a> Audit<'a> {
    /// A new run.
    #[must_use]
    pub fn new(repo: &'a Repo, profile: &'a Profile, stock: &'a Stock) -> Self {
        Self {
            repo,
            profile,
            stock,
            report: RefCell::default(),
        }
    }

    /// Lets one check look, keeps the result and judges it.
    pub fn run(&self, check: &dyn Check) -> Judged {
        if check.means() == Means::Build && !self.profile.builds() {
            return self.skip(check, Reason("needs build".into()));
        }
        let id = check.id();
        let Some(weight) = self.profile.weight(id) else {
            return self.skip(check, Reason("off in this profile".into()));
        };
        let found = match check.inspect(self.repo, &self.profile.allowed(id)) {
            Inspection::Looked(found) => found,
            Inspection::CouldNot(why) => {
                let judged = match weight {
                    Weight::Block => {
                        Judged::Red(format!("{}: could not look: {}", id.text(), why.0))
                    }
                    Weight::Warn => Judged::Skipped(why.clone()),
                };
                self.keep(check, Outcome::Skipped(why));
                return judged;
            }
        };
        let taken = self.stock.sort(self.repo.id(), id, found);
        let judged = match (&taken, weight) {
            (Taken::NotTaken(_), Weight::Block) => Judged::Red(match self.repo.id().0 {
                0 => format!("{}: no repo id: stock not applied", id.text()),
                _ => format!("stock not taken for {}/{}", self.repo.name().0, id.text()),
            }),
            (Taken::NotTaken(found), Weight::Warn) => Judged::NotTaken(found.0.len()),
            (Taken::Sorted(s), _) if s.new.0.is_empty() => Judged::Clean,
            (Taken::Sorted(s), Weight::Warn) => Judged::Noted(s.new.0.len()),
            (Taken::Sorted(s), Weight::Block) => Judged::Red(
                s.new
                    .0
                    .iter()
                    .map(|f| format!("{}: {} {f}", id.text(), f.place.krate.0))
                    .collect::<Vec<_>>()
                    .join("; "),
            ),
        };
        self.keep(check, Outcome::Looked(taken));
        judged
    }

    fn skip(&self, check: &dyn Check, why: Reason) -> Judged {
        self.keep(check, Outcome::Skipped(why.clone()));
        Judged::Skipped(why)
    }

    fn keep(&self, check: &dyn Check, outcome: Outcome) {
        self.report.borrow_mut().0.push(Entry {
            check: check.id(),
            rule: check.rule(),
            fix: check.fix(),
            outcome,
        });
    }

    /// The report when the run is over.
    #[must_use]
    pub fn into_report(self) -> Report {
        self.report.into_inner()
    }
}

/// The one place that reads the two states of a stock lookup.
impl Taken {
    /// Everything found, old and new.
    pub(crate) fn found(&self) -> Vec<&Finding> {
        match self {
            Taken::Sorted(s) => s.new.0.iter().chain(&s.old.0).collect(),
            Taken::NotTaken(f) => f.0.iter().collect(),
        }
    }

    /// The state in words, for the report.
    pub(crate) fn state(&self) -> String {
        match self {
            Taken::Sorted(s) => format!("{} new, {} gone", s.new.0.len(), s.gone.len()),
            Taken::NotTaken(_) => "stock not taken".to_owned(),
        }
    }
}
