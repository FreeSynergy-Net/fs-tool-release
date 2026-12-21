//! The lease of a shared wait: one process waits for a head, the others read its result.
//!
//! Pattern: Lease (a file with the holder's pid, the start and the expiry; created exclusively; a lease whose expiry has passed belongs to a dead
//! holder and is taken over; the holder refreshes the expiry at every poll, so a live holder keeps it however long the wait is).

use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct Body {
    pid: u32,
    started: u64,
    expires: u64,
}

/// The lease of the holder (removed when the holder is done).
#[derive(Debug)]
pub struct Lease {
    path: PathBuf,
    pid: u32,
    started: u64,
}

/// What `take` found.
#[derive(Debug)]
pub enum Taken {
    /// This process waits; the others read its result.
    Holder(Lease),
    /// Another process holds a live lease until `expires` (unix seconds).
    Follower { pid: u32, expires: u64 },
}

fn write(path: &Path, body: &Body, exclusive: bool) -> std::io::Result<()> {
    let text = toml::to_string(body).map_err(std::io::Error::other)?;
    let mut options = OpenOptions::new();
    options.write(true);
    if exclusive {
        options.create_new(true);
    } else {
        options.truncate(true);
    }
    options.open(path)?.write_all(text.as_bytes())
}

/// Takes the lease `<key>.lock` in `dir`, or says who holds it. An expired lease is removed and taken in one go (two askers racing: only one
/// `create_new` wins, the other is a follower).
///
/// # Errors
/// An I/O error of the folder.
pub fn take(dir: &Path, key: &str, pid: u32, now: u64, ttl: u64) -> std::io::Result<Taken> {
    fs::create_dir_all(dir)?;
    let path = dir.join(format!("{key}.lock"));
    let mine = Body {
        pid,
        started: now,
        expires: now + ttl,
    };
    for _ in 0..2 {
        match write(&path, &mine, true) {
            Ok(()) => {
                return Ok(Taken::Holder(Lease {
                    path,
                    pid,
                    started: now,
                }))
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                let held: Option<Body> = fs::read_to_string(&path)
                    .ok()
                    .and_then(|t| toml::from_str(&t).ok());
                match held {
                    Some(b) if b.expires > now => {
                        return Ok(Taken::Follower {
                            pid: b.pid,
                            expires: b.expires,
                        })
                    }
                    _ => drop(fs::remove_file(&path)),
                }
            }
            Err(e) => return Err(e),
        }
    }
    Ok(Taken::Follower {
        pid: 0,
        expires: now + ttl,
    })
}

impl Lease {
    /// The holder is alive: the expiry moves on.
    pub fn refresh(&self, now: u64, ttl: u64) {
        drop(write(
            &self.path,
            &Body {
                pid: self.pid,
                started: self.started,
                expires: now + ttl,
            },
            false,
        ));
    }

    /// The holder is done.
    pub fn release(self) {
        drop(fs::remove_file(&self.path));
    }
}
