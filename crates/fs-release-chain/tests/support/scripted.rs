//! Scripted runner for the step tests: the identity gate script and `git ls-remote` answer what the test says, everything
//! else is real git on the local repos of the test world. Included with `#[path]` by the tests that need it.

use std::cell::RefCell;
use std::io;

use fs_release_chain::ctx::{Ctx, Timing};
use fs_release_chain::ledger::Ledger;
use fs_release_chain::meta::Reach;
use fs_release_chain::steps::{Frame, Step};
use fs_tool_sys::outcome::Stop;
use fs_tool_sys::sys::{Cmd, Out, Runner, SystemRunner};

use crate::support::World;

/// Answers the identity gate and `ls-remote` as told, records every call, hands the rest to the real runner.
pub struct Scripted {
    pub inner: SystemRunner,
    pub identity: Option<(i32, &'static str)>,
    pub ls_remote: String,
    pub calls: RefCell<Vec<String>>,
}

impl Scripted {
    pub fn new(w: &World) -> Scripted {
        Scripted {
            inner: w.runner(),
            identity: Some((0, "identity ok: 1 commit(s)")),
            ls_remote: String::new(),
            calls: RefCell::new(Vec::new()),
        }
    }

    pub fn called(&self, what: &str) -> bool {
        self.calls.borrow().iter().any(|c| c.contains(what))
    }
}

impl Runner for Scripted {
    fn run(&self, cmd: &Cmd) -> io::Result<Out> {
        self.calls
            .borrow_mut()
            .push(format!("{} {}", cmd.program, cmd.args.join(" ")));
        if cmd.program.ends_with("scripts/identity-check") {
            let (code, text) = self.identity.expect("identity scripted");
            return Ok(Out {
                code,
                stdout: if code == 0 {
                    text.into()
                } else {
                    String::new()
                },
                stderr: if code == 0 {
                    String::new()
                } else {
                    text.into()
                },
            });
        }
        if cmd.args.first().map(String::as_str) == Some("ls-remote") {
            return Ok(Out {
                stdout: self.ls_remote.clone(),
                ..Out::default()
            });
        }
        self.inner.run(cmd)
    }
}

/// Runs one step at the head of the work repo.
pub fn run_step(
    w: &World,
    runner: &Scripted,
    step: &dyn Step,
    version: &str,
) -> Result<String, Stop> {
    let mut t = w.target();
    t.slug = "FreeSynergy-Net/fs-demo".into();
    t.version = version.to_string();
    let ledger = Ledger::new(&t.state_dir, &t.version);
    let ctx = Ctx::new(t, Reach::Shared, Timing::standard(), runner, &w.clock);
    let head = w.head();
    step.run(&Frame {
        ctx: &ctx,
        ledger: &ledger,
        head: &head,
    })
    .map(|n| n.text)
}

pub fn red_line(r: Result<String, Stop>) -> String {
    match r {
        Err(Stop::Red { line }) => line,
        other => panic!("expected red, got {other:?}"),
    }
}
