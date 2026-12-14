//! Pattern: Facade – the crate root only names the parts of the OKF bundle check (`fs-okf check <knowledge-dir>`); each part is one small file.
//!
//! The check is offline and deterministic: the same bundle gives the same lines in the same order. One line per finding, `path: rule: reason`.

pub mod bundle;
pub mod check;
pub mod checks;
pub mod cli;
pub mod data;
pub mod finding;
pub mod frontmatter;
pub mod page;
pub mod stock;
