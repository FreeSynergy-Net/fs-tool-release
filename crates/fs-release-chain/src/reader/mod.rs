//! The GitHub reader: ONE place that reads GitHub for the chain, counted, cached and gated by a budget.
//!
//! Pattern: Decorator (a [`Source`] is wrapped by `Gated` (budget, real calls only), then `Cached` (answers, conditional requests), then `Counted`
//! (one record per ask); a test puts a fake source at the bottom and tests each layer alone). The numbers are the data of the profile `github-reader`.

mod cache;
mod count;
mod gate;
mod lock;
mod profile;
mod raw;
mod stack;
mod types;

pub use cache::Cached;
pub use count::{summary, Counted};
pub use gate::{known, Gated, Known};
pub use lock::{take, Lease, Taken};
pub use profile::ReaderProfile;
pub use raw::{parse as parse_http, RawGh};
pub use stack::{read, setup, state_dir};
pub use types::{session_name, Answer, Request, Source, SystemWall, Via, Wall};
