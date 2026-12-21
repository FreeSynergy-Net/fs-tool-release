//! Pattern: Template Method – one walk over the lines of a [`Status`], two outputs: the text of the command line and the
//! generated markdown checklist page (for the wiki). Every word comes from the words file.

use std::fmt::Write;

use crate::git::short;
use crate::status::state::StepState;
use crate::status::Status;

impl Status {
    /// The plain text a person reads in a terminal.
    #[must_use]
    pub fn text(&self) -> String {
        let say = |key: &str, args: &[&str]| self.words().fill(key, args);
        let head = self
            .head
            .as_deref()
            .map_or_else(|| say("head.none", &[]), |h| short(h).to_string());
        let mut out = say("title.line", &[&self.repo, &self.branch, &head]);
        out.push('\n');
        for line in &self.lines {
            let mark = say(&format!("mark.{}", mark_of(&line.state)), &[]);
            let state = say(line.state.key(), &[]);
            let reason = line.state.reason().text();
            let _ = writeln!(
                out,
                " {mark} {:>2} {:<22} {state}{}{reason}",
                line.id,
                line.title,
                gap(reason)
            );
        }
        let _ = writeln!(
            out,
            "{}",
            say("percent.line", &[&self.percent().to_string()])
        );
        for other in &self.siblings {
            let _ = writeln!(out, "{}", say("sibling.line", &[&other.branch]));
        }
        out
    }

    /// The same facts as a markdown checklist page; generated, never edited by hand.
    #[must_use]
    pub fn markdown(&self) -> String {
        let say = |key: &str, args: &[&str]| self.words().fill(key, args);
        let mut out = format!("# {}\n\n", say("title.page", &[&self.repo, &self.branch]));
        let _ = writeln!(
            out,
            "{}\n",
            say("percent.line", &[&self.percent().to_string()])
        );
        for line in &self.lines {
            let tick = if line.state.is_done() { "x" } else { " " };
            let state = say(line.state.key(), &[]);
            let reason = line.state.reason().text();
            let _ = writeln!(
                out,
                "- [{tick}] {}. {} ({}): {state}{}{reason}",
                line.id,
                line.title,
                line.actor,
                gap(reason)
            );
        }
        for other in &self.siblings {
            let _ = writeln!(out, "\n{}", say("sibling.line", &[&other.branch]));
        }
        out
    }
}

/// The separator between a state word and its reason, none when there is no reason.
fn gap(reason: &str) -> &'static str {
    if reason.is_empty() {
        ""
    } else {
        ": "
    }
}

/// The key of the mark of a state.
fn mark_of(state: &StepState) -> &'static str {
    state.key().trim_start_matches("state.")
}
