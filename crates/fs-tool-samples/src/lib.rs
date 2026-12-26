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
//! [`audit`] (the word `samples.check`) judges an EXISTING sample file by the rules of the object host's sample start and names every
//! fault with its fix; the make step and the check share the rules of one value ([`rules`]).
//!
//! STATE: the generator of sample records is no dependency yet (it is not in the registry). The port [`RecordMaker`] stands for it; the
//! command answers every wish with [`NoGenerator`] (refused by name), so today it writes only the empty file of a module without wishes.

mod audit;
mod audit_file;
mod audit_record;
mod audit_value;
mod check;
pub mod cli;
pub mod cli_check;
mod error;
mod ids;
pub mod limits;
mod make;
mod record;
pub mod rules;
mod sheet;
mod wish;
mod write;

pub use audit::{audit, Finding};
pub use audit_file::{file_problem, FILES_FOLDER};
pub use check::{check, compare, Drift};
pub use error::MakeError;
pub use ids::record_id;
pub use make::{make, MakeInput};
pub use record::{NoGenerator, RecordMaker, SampleRecord, Value};
pub use sheet::{Sheet, SheetField, SheetKind};
pub use wish::{read_wishes, Wish, SAMPLE_KEYS, SET_KEYS};
pub use write::HEAD;
