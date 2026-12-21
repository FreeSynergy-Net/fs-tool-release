//! `fs-release-chain budget`: the real GitHub budget and the asks of the last two hours.
//!
//! Pattern: Facade (one command over the reader: the free `rate_limit` read, the known note of the last answer, the counter's summary).

use crate::reader::{self, session_name, ReaderProfile, Request, SystemWall, Wall};
use crate::sys::SystemRunner;

/// Prints the budget; exit 0 when it could be read, 1 otherwise.
#[must_use]
pub fn print() -> i32 {
    let profile = ReaderProfile::standard();
    let dir = match reader::state_dir() {
        Ok(d) => d,
        Err(e) => {
            println!("RED {e:?}");
            return 1;
        }
    };
    let wall = SystemWall;
    let runner = SystemRunner::default();
    let answer = reader::read(
        &runner,
        &profile,
        &wall,
        &dir,
        &session_name(),
        &Request::fresh("rate_limit"),
    );
    match answer {
        Ok(a) => {
            let core = serde_json::from_str::<serde_json::Value>(&a.body)
                .map(|v| v["resources"]["core"].clone())
                .unwrap_or_default();
            let (limit, left, reset) = (
                core["limit"].as_u64(),
                core["remaining"].as_u64(),
                core["reset"].as_u64(),
            );
            let in_secs = reset.map_or(0, |r| r.saturating_sub(wall.secs()));
            println!(
                "DONE budget core {}/{} left, resets in {in_secs}s; floor {} (profile {}), session {}",
                left.map_or("?".into(), |n| n.to_string()),
                limit.map_or("?".into(), |n| n.to_string()),
                profile.floor,
                profile.name,
                session_name()
            );
        }
        Err(e) => {
            println!("RED budget: {e:?}");
            return 1;
        }
    }
    let hour = wall.secs() / 3600;
    for h in [hour, hour.saturating_sub(1)] {
        for line in reader::summary(&dir, h) {
            println!("hour {h}: {line}");
        }
    }
    0
}
