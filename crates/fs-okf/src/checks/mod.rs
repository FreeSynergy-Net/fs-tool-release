//! Pattern: Facade – the checks of the bundle gate, one file per rule; the list of all of them is `registry::all`.

mod conformance;
mod file_names;
mod generated;
mod index_lists;
mod links;
mod public_text;
mod registry;
mod sources;
mod types;

pub use conformance::{Conformance, OkfValidator, SpecCheck};
pub use generated::body_hash;
pub use registry::all;
