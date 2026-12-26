//! Regenerates the Rust code of a contract crate from its schema folder, driven by ONE config file (`capnp-gen.toml`).
//!
//! Pattern: Template method (read config, compile, generate) over a Value Object (`config::Config`). The tool knows no schema name, no
//! output folder and no crate: all three come from the config of the contract crate it runs for, so every contract crate has its own
//! small file and the same tool. `check` runs the same steps into a scratch folder and compares with what is committed (the guard test of
//! a contract crate and the CI step).

pub mod compare;
pub mod config;
pub mod generate;

pub use compare::check;
pub use generate::{Written, read_config, run};
