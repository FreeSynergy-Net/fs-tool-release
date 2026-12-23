//! Pattern: Facade (the allow list of the registry and the tag version, shared by the index writer and the release chain).

pub mod allow;
pub mod security;
pub mod skip;
pub mod skip_package;
mod tag;

pub use allow::{
    list_tags, name_ok, parse_allow, parse_allow_file, url_of, Allow, Source, TagInfo,
};
pub use security::Listed;
pub use skip::{CheckedIn, Reason, SemverSkip};
pub use skip_package::PackageSkip;
pub use tag::{crate_of_ref, form_of_ref, version_of_ref, TagForm};
