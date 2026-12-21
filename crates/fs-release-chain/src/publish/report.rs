//! Pattern: Value Object – the ONE line the command prints and its exit code (`DISPATCHED`, `DRY-RUN`, `HALT`, `RED`).

/// How the command ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Report {
    /// The workflow was dispatched; the text is the run URL.
    Dispatched(String),
    /// A dry run: nothing was dispatched; the text says what would be.
    DryRun(String),
    /// Somebody else has to act first (exit 10).
    Halt(String),
    /// Refused or failed (exit 1).
    Red(String),
}

impl Report {
    /// The line for the strategy's report.
    #[must_use]
    pub fn line(&self) -> String {
        match self {
            Report::Dispatched(t) => format!("DISPATCHED {t}"),
            Report::DryRun(t) => format!("DRY-RUN {t}"),
            Report::Halt(t) => format!("HALT {t}"),
            Report::Red(t) => format!("RED {t}"),
        }
    }

    /// The exit code: 0 done, 10 halt, 1 red.
    #[must_use]
    pub fn code(&self) -> i32 {
        match self {
            Report::Dispatched(_) | Report::DryRun(_) => 0,
            Report::Halt(_) => 10,
            Report::Red(_) => 1,
        }
    }
}
