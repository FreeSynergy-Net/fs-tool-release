//! Pattern: none (module list and re-exports of the make step of sample data).
//!
//! `fs-tool-samples`: the make step that writes a module's `samples.toml` ONCE, at build time, from the module sheet
//! (`catalog/commands.json`) and the `[sample]` wishes of the program descriptions. The file is then shipped and signed with the module
//! package like any data file, and the object host serves it in its sample start; generated sample data is never code in a process.
//!
//! The steps: [`Sheet::from_catalog`] reads the sheet with the reader of the host, [`read_wishes`] takes the wishes for this module from a
//! description, [`make`] asks a [`RecordMaker`] for the records of each wish, checks them against their kind, gives each its stable id
//! ([`record_id`]) and writes the text byte-stable; [`check`] is the drift check of `--check`. Every input is bounded ([`limits`]).
//!
//! STATE: the generator of sample records is no dependency yet (it is not in the registry). The port [`RecordMaker`] stands for it; the
//! command answers every wish with [`NoGenerator`] (refused by name), so today it writes only the empty file of a module without wishes.

mod check;
pub mod cli;
mod error;
mod ids;
pub mod limits;
mod make;
mod record;
mod sheet;
mod wish;
mod write;

pub use check::{check, compare, Drift};
pub use error::MakeError;
pub use ids::record_id;
pub use make::{make, MakeInput};
pub use record::{NoGenerator, RecordMaker, SampleRecord, Value};
pub use sheet::{Sheet, SheetField, SheetKind};
pub use wish::{read_wishes, Wish, SAMPLE_KEYS, SET_KEYS};
pub use write::HEAD;
