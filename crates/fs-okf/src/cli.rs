//! Pattern: Command – `fs-okf check <knowledge-dir> [--data <dir>] [--list-old-stock | --write-old-stock]` as one function that returns the lines to print and the exit code.

use std::path::{Path, PathBuf};

use crate::bundle::Bundle;
use crate::checks;
use crate::data::Data;
use crate::finding::Finding;
use crate::stock::Stock;

/// What a run prints and how it ends.
#[derive(Debug, PartialEq, Eq)]
pub struct Outcome {
    pub lines: Vec<String>,
    /// 0 green, 1 findings outside the old stock, 2 the run itself could not be done.
    pub code: i32,
}

impl Outcome {
    fn broken(why: impl Into<String>) -> Self {
        Self {
            lines: vec![format!("fs-okf: {}", why.into())],
            code: 2,
        }
    }
}

/// What the caller asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    Check,
    ListOldStock,
    WriteOldStock,
}

#[derive(Debug, Clone)]
pub struct Args {
    pub knowledge: PathBuf,
    pub data: PathBuf,
    pub mode: Mode,
}

impl Args {
    /// # Errors
    /// The usage line when the arguments do not fit.
    pub fn parse(args: &[String]) -> Result<Self, String> {
        const USAGE: &str = "usage: fs-okf check <knowledge-dir> [--data <dir>] [--list-old-stock | --write-old-stock]";
        let mut it = args.iter();
        if it.next().map(String::as_str) != Some("check") {
            return Err(USAGE.to_string());
        }
        let (mut knowledge, mut data, mut mode) = (None, PathBuf::from("data"), Mode::Check);
        while let Some(a) = it.next() {
            match a.as_str() {
                "--data" => data = PathBuf::from(it.next().ok_or(USAGE)?),
                "--list-old-stock" => mode = Mode::ListOldStock,
                "--write-old-stock" => mode = Mode::WriteOldStock,
                other if !other.starts_with('-') && knowledge.is_none() => {
                    knowledge = Some(PathBuf::from(other));
                }
                _ => return Err(USAGE.to_string()),
            }
        }
        Ok(Self {
            knowledge: knowledge.ok_or(USAGE)?,
            data,
            mode,
        })
    }
}

/// Run the check once.
#[must_use]
pub fn run(args: &Args) -> Outcome {
    let data = match Data::load(&args.data, &args.knowledge) {
        Ok(d) => d,
        Err(e) => return Outcome::broken(e),
    };
    let stock = match Stock::parse(&data.old_stock) {
        Ok(s) => s,
        Err(e) => return Outcome::broken(e),
    };
    if args.mode == Mode::ListOldStock {
        return Outcome {
            lines: stock.lines(),
            code: 0,
        };
    }
    let findings = match all_findings(&args.knowledge, &data) {
        Ok(f) => f,
        Err(e) => return Outcome::broken(e),
    };
    if args.mode == Mode::WriteOldStock {
        return Outcome {
            lines: Stock::of(&findings).lines(),
            code: 0,
        };
    }
    let red = stock.judge(&findings);
    let code = i32::from(!red.is_empty());
    Outcome {
        lines: red.iter().map(ToString::to_string).collect(),
        code,
    }
}

fn all_findings(knowledge: &Path, data: &Data) -> Result<Vec<Finding>, String> {
    let bundle = Bundle::load(knowledge)?;
    let mut findings: Vec<Finding> = checks::all(data)?
        .iter()
        .flat_map(|c| c.run(&bundle))
        .collect();
    findings.sort();
    findings.dedup();
    Ok(findings)
}
