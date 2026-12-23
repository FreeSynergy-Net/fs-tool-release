//! Pattern: Command – the arguments of `fs-release-chain publish` and the real run: reads the profile and the words, builds the reader's
//! stack, hands over to the flow and prints the one line.

use std::path::PathBuf;

use clap::Args;

use super::{execute, Facts, Inputs, KeyRef, Report, Settings};
use crate::reader::{self, ReaderProfile, SystemWall};
use crate::status::words::Words;
use fs_tool_sys::sys::{SystemClock, SystemRunner};

/// The arguments of `publish`.
#[derive(Args)]
pub struct PublishArgs {
    /// Read everything, dispatch nothing: print the number of repos, the `key_ref` and the command that would run.
    #[arg(long)]
    pub dry_run: bool,
    /// The commit of fs-release the key is read from (40 lower-case hex); default: `key-ref` of `data/publish.toml`.
    #[arg(long)]
    pub key_ref: Option<String>,
    /// The release repo checkout (`data/publish.toml` and the words file).
    #[arg(long, default_value = ".")]
    pub release_dir: PathBuf,
    /// The language of the words file.
    #[arg(long, default_value = "en")]
    pub language: String,
}

/// Runs the command and returns the exit code (0 done, 10 halt, 1 red).
#[must_use]
pub fn run(args: &PublishArgs) -> i32 {
    let report = build(args);
    println!("{}", report.line());
    report.code()
}

fn build(args: &PublishArgs) -> Report {
    // The two fallback sentences below ("publish settings", "publish words") are bare strings ON PURPOSE: they report that the settings or the
    // words file themselves cannot be loaded, so no word key can be read yet (chicken and egg). Exception of CLAUDE.md §7a.12.
    let settings = match Settings::load(&args.release_dir) {
        Ok(s) => s,
        Err(e) => return Report::Red(format!("publish settings: {e}")),
    };
    let words = match Words::load(&args.release_dir.join(&settings.words_file), &args.language) {
        Ok(w) => w,
        Err(e) => return Report::Red(format!("publish words: {e}")),
    };
    let given = args.key_ref.as_deref().unwrap_or(&settings.key_ref);
    let key_ref = match KeyRef::parse(given) {
        Ok(k) => k,
        Err(bad) => return Report::Red(words.fill("red.key-ref", &[&bad])),
    };
    let dir = match reader::state_dir() {
        Ok(d) => d,
        Err(e) => return Report::Red(format!("publish reader: {e:?}")),
    };
    let (runner, wall, clock) = (SystemRunner::default(), SystemWall, SystemClock::new());
    let (profile, session) = (ReaderProfile::standard(), reader::session_name());
    let facts = Facts {
        runner: &runner,
        profile: &profile,
        wall: &wall,
        dir: &dir,
        session: &session,
        words: &words,
    };
    execute(&Inputs {
        settings: &settings,
        words: &words,
        key_ref: &key_ref,
        dry_run: args.dry_run,
        facts: &facts,
        runner: &runner,
        clock: &clock,
    })
}
