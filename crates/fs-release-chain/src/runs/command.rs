//! Pattern: Command – the nested actions of `fs-release-chain runs` (start, note, list, show): reads the profile and the words,
//! hands each action to its function, prints the lines it returns. Every readable word is a key of the words file.

use std::path::PathBuf;

use clap::{Args, Subcommand};

use crate::runs::{
    actions, children, ChildCx, DataTargets, FileRunStore, RunError, RunRules, Verdict,
};
use crate::status::run::WORDS_FILE;
use crate::status::words::Words;

/// The arguments of `runs`: the actions and the places every action shares.
#[derive(Args)]
pub struct RunsArgs {
    #[command(subcommand)]
    pub action: Action,
    /// The release repo checkout (`data/runs.toml`, the workflows and the words file).
    #[arg(long, global = true, default_value = ".")]
    pub release_dir: PathBuf,
    /// The directory of the run files; default: `dir` of `data/runs.toml`.
    #[arg(long, global = true)]
    pub runs_dir: Option<PathBuf>,
    /// The language of the words file.
    #[arg(long, global = true, default_value = "en")]
    pub language: String,
}

/// What `runs` can do.
#[derive(Subcommand)]
pub enum Action {
    /// Start a run: refuses a second run of the same repo and branch and a kind that is no `build*` workflow.
    Start {
        /// The kind: the name of a `build*` workflow.
        kind: String,
        #[arg(long)]
        repo: String,
        #[arg(long)]
        branch: String,
        /// A reference to the task the run serves (free text).
        #[arg(long)]
        task: Option<String>,
    },
    /// Set a note fact of a run, or the required `what-is-it` line (with the three parts as options).
    Note {
        id: String,
        /// A note word of the profile, or `what-is-it`.
        word: String,
        /// The fact (not for `what-is-it`).
        value: Option<String>,
        /// `what-is-it`: object, value, variant or profile.
        #[arg(long)]
        object_kind: Option<String>,
        /// `what-is-it`: the users, 2 to 3 (comma separated or repeated).
        #[arg(long, value_delimiter = ',')]
        used_by: Vec<String>,
        /// `what-is-it`: why fewer than two users are enough.
        #[arg(long)]
        single_user_reason: Option<String>,
        /// `what-is-it`: what it is a kind of.
        #[arg(long)]
        kind_of: Option<String>,
    },
    /// Create a child run of a `build` run for one target (a re-run is a new child; the old ones stay as history).
    Child {
        parent: String,
        /// A family word of `data/run-targets.toml` that applies to the package.
        target: String,
        /// The children this one waits for (ids of children of the same parent).
        #[arg(long)]
        depends_on: Vec<String>,
    },
    /// Create every missing child for the targets that apply to the package (existing children stay).
    Spawn { parent: String },
    /// Record the result of a child at exactly one head (interim for BW-5).
    Result {
        child: String,
        #[arg(long)]
        head: String,
        #[arg(long, conflicts_with = "red")]
        green: bool,
        #[arg(long)]
        red: bool,
        /// A TOML list of `[[error]]` entries (crate, file, line, message), kept next to the record.
        #[arg(long)]
        errors_file: Option<PathBuf>,
    },
    /// Print which children must run now at a head, read only.
    Plan {
        parent: String,
        #[arg(long)]
        head: String,
    },
    /// Print ONE merged, sorted list of the errors of all targets at a head, read only.
    Errors {
        parent: String,
        #[arg(long)]
        head: String,
    },
    /// Print whether the run is done at a head: every required child green; read only.
    Done {
        parent: String,
        #[arg(long)]
        head: String,
    },
    /// List the runs, read only.
    List,
    /// Show one run, read only.
    Show {
        id: String,
        /// Print the closed JSON of the run wire (run, repo, branch, head, steps, siblings): the steps are read from the
        /// clone in `--repo-dir`, like `status`.
        #[arg(long)]
        json: bool,
        /// With `--json`: the clone of the run's repo.
        #[arg(long, default_value = ".")]
        repo_dir: PathBuf,
    },
}

/// Runs the command and returns the exit code (0 when done, 1 when refused).
#[must_use]
pub fn run(args: &RunsArgs) -> i32 {
    let words = match Words::load(&args.release_dir.join(WORDS_FILE), &args.language) {
        Ok(w) => w,
        Err(e) => {
            println!("RED runs {e}");
            return 1;
        }
    };
    match execute(args, &words) {
        Ok(lines) => {
            for line in lines {
                println!("{line}");
            }
            0
        }
        Err(e) => {
            println!("RED runs {}", e.say(&words));
            1
        }
    }
}

fn execute(args: &RunsArgs, words: &Words) -> Result<Vec<String>, RunError> {
    let rules = RunRules::load(&args.release_dir)?;
    let store = FileRunStore::new(rules.dir_for(args.runs_dir.as_deref()));
    let ctx = actions::Shared {
        rules: &rules,
        store: &store,
        words,
        release_dir: &args.release_dir,
    };
    match &args.action {
        Action::Start {
            kind,
            repo,
            branch,
            task,
        } => actions::start(&ctx, kind, repo, branch, task.as_deref()),
        Action::Note {
            id,
            word,
            value,
            object_kind,
            used_by,
            single_user_reason,
            kind_of,
        } => actions::note(
            &ctx,
            id,
            word,
            &actions::Given {
                value: value.as_deref(),
                object_kind: object_kind.as_deref(),
                used_by,
                single_user_reason: single_user_reason.as_deref(),
                kind_of: kind_of.as_deref(),
            },
        ),
        Action::List => actions::list(&ctx),
        Action::Child { .. }
        | Action::Spawn { .. }
        | Action::Result { .. }
        | Action::Plan { .. }
        | Action::Errors { .. }
        | Action::Done { .. } => {
            let targets = DataTargets::load(&args.release_dir)?;
            execute_child(
                &ChildCx {
                    shared: &ctx,
                    targets: &targets,
                },
                &args.action,
            )
        }
        Action::Show {
            id,
            json: false,
            repo_dir: _,
        } => actions::show(&ctx, id),
        Action::Show {
            id,
            json: true,
            repo_dir,
        } => actions::show_json(&ctx, id, repo_dir, args.runs_dir.as_deref(), &args.language),
    }
}

fn execute_child(cx: &ChildCx, action: &Action) -> Result<Vec<String>, RunError> {
    match action {
        Action::Child {
            parent,
            target,
            depends_on,
        } => children::child(cx, parent, target, depends_on),
        Action::Spawn { parent } => children::spawn(cx, parent),
        Action::Result {
            child,
            head,
            green,
            red,
            errors_file,
        } => {
            let verdict = match (green, red) {
                (true, false) => Verdict::Green,
                (false, true) => Verdict::Red,
                _ => return Err(RunError::new("err.verdict", &[])),
            };
            children::result(cx, child, head, verdict, errors_file.as_deref())
        }
        Action::Plan { parent, head } => children::plan(cx, parent, head),
        Action::Errors { parent, head } => children::errors(cx, parent, head),
        Action::Done { parent, head } => children::done(cx, parent, head),
        _ => Ok(Vec::new()),
    }
}
