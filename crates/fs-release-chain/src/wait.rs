//! `fs-release-chain wait`: wait for the CI runs of ONE head; many askers share ONE loop.
//!
//! Pattern: Facade over the poll state (`poll::wait`) with a lease (`reader::take`): the holder polls through the counted, cached reader and writes the
//! result next to its lease; a follower reads that result instead of polling itself; a dead holder's lease expires and the next asker takes over.
//! It only READS: it never re-runs or re-dispatches a run (that stays the chain's step with its own marker), and the budget gate may answer
//! with a Halt `github-budget` and `retry-after`.

use std::fs;
use std::path::Path;
use std::time::Duration;

use crate::args::Common;
use crate::cli::build_target;
use crate::ctx::{Ctx, Timing, MIN_POLL};
use crate::meta::Reach;
use crate::outcome::Stop;
use crate::poll::{self, Filter, Verdict};
use crate::reader::{self, Lease, SystemWall, Taken, Wall};
use crate::sys::{SystemRunner, SystemWait, Wait};
use fs_kernel_types::Monotonic;

/// A clock whose sleep refreshes the lease first: a live holder keeps it however long the wait is.
struct Leasing<'a> {
    inner: &'a SystemWait,
    lease: &'a Lease,
    ttl: u64,
}

impl Monotonic for Leasing<'_> {
    fn elapsed(&self) -> Duration {
        self.inner.elapsed()
    }
}

impl Wait for Leasing<'_> {
    fn sleep(&self, d: Duration) {
        self.lease.refresh(SystemWall.secs(), self.ttl);
        self.inner.sleep(d);
    }
}

fn line_of(slug: &str, head: &str, result: &Result<Verdict, Stop>) -> (i32, String) {
    let short = head.get(..8).unwrap_or(head);
    match result {
        Ok(Verdict::Green(runs)) => (0, format!("DONE wait ci {slug} {short}: green ({} runs)", runs.len())),
        Ok(Verdict::Red(run)) => (1, format!("RED wait ci {slug} {short}: {} #{} is red", run.workflow, run.id)),
        Ok(Verdict::Missing) => (10, format!("HALT wait ci {slug} {short}: no run started for this head (needs: a push or a run)")),
        Err(Stop::Halt { reason, needs }) => (10, format!("HALT wait ci {slug} {short}: {reason}: {needs}")),
        Err(Stop::Red { line }) => (1, format!("RED wait ci {slug} {short}: {line}")),
    }
}

fn result_file(dir: &Path, key: &str) -> std::path::PathBuf {
    dir.join(format!("{key}.result"))
}

/// A follower: the result the holder left, when it is newer than the follower's start.
fn leftover(dir: &Path, key: &str, since: u64) -> Option<(i32, String)> {
    let text = fs::read_to_string(result_file(dir, key)).ok()?;
    let mut parts = text.splitn(3, '\n');
    let at: u64 = parts.next()?.parse().ok()?;
    let code: i32 = parts.next()?.parse().ok()?;
    (at >= since).then(|| (code, parts.next().unwrap_or("").trim().to_owned()))
}

/// Runs the command for the head of `c` (`--head`, else the head of the clone) and returns the exit code (0 green, 1 red, 10 halt).
#[must_use]
pub fn run(c: &Common) -> i32 {
    let runner = SystemRunner::default();
    let clock = SystemWait::new();
    let target = match build_target(c, &runner) {
        Ok(t) => t,
        Err(why) => {
            println!("RED wait {why}");
            return 1;
        }
    };
    let Some(head) = c.head.clone().filter(|h| h.len() == 40) else {
        println!("RED wait: --head <the FULL 40-character sha> is needed (a branch name or a short sha is never a cache key)");
        return 1;
    };
    let setup = match reader::setup() {
        Ok(s) => s,
        Err(e) => {
            println!("RED wait {e:?}");
            return 1;
        }
    };
    let slug = target.slug.clone();
    let key = format!("{}-{head}", slug.replace('/', "_"));
    let dir = setup.dir.join("waits");
    let began = SystemWall.secs();
    loop {
        let now = SystemWall.secs();
        match reader::take(
            &dir,
            &key,
            std::process::id(),
            now,
            setup.profile.lock_seconds,
        ) {
            Ok(Taken::Holder(lease)) => {
                let leasing = Leasing {
                    inner: &clock,
                    lease: &lease,
                    ttl: setup.profile.lock_seconds,
                };
                let mut timing = Timing::standard();
                timing.poll = Duration::from_secs(setup.profile.wait_interval).max(MIN_POLL);
                timing.poll_max = Duration::from_secs(setup.profile.backoff_max).max(timing.poll);
                let mut ctx = Ctx::new(target.clone(), Reach::Local, timing, &runner, &leasing);
                ctx.reader = Some(setup.clone());
                let filter = Filter {
                    sha: head.clone(),
                    ..Filter::default()
                };
                let outcome = poll::wait(&ctx, &slug, &filter);
                let (code, line) = line_of(&slug, &head, &outcome);
                drop(fs::write(
                    result_file(&dir, &key),
                    format!("{}\n{code}\n{line}\n", SystemWall.secs()),
                ));
                lease.release();
                println!("{line}");
                return code;
            }
            Ok(Taken::Follower { .. }) => {
                if let Some((code, line)) = leftover(&dir, &key, began) {
                    println!("{line} (the result of the waiting process)");
                    return code;
                }
                clock.sleep(Duration::from_secs(setup.profile.follower_poll));
            }
            Err(e) => {
                println!("RED wait: the lease folder: {e}");
                return 1;
            }
        }
    }
}
