//! Pattern: Registry – the list of all checks of the bundle gate; a new rule is one new file and one line here.

use super::{file_names, generated, index_lists, links, public_text, sources, types};
use super::{OkfValidator, SpecCheck};
use crate::check::Check;
use crate::data::Data;

/// Every check, in the order their findings are produced (the output is sorted afterwards).
///
/// # Errors
/// A forbidden-text pattern in the data is not a valid regular expression.
pub fn all(data: &Data) -> Result<Vec<Box<dyn Check>>, String> {
    Ok(vec![
        Box::new(SpecCheck::new(Box::new(OkfValidator))),
        Box::new(types::FrontmatterValid),
        Box::new(types::TypePresent),
        Box::new(types::TypeKnown::new(data.types.clone())),
        Box::new(sources::SourcesPresent),
        Box::new(links::LinksResolve),
        Box::new(index_lists::IndexLists),
        Box::new(generated::Generated),
        Box::new(public_text::PublicText::new(&data.forbidden, &data.names)?),
        Box::new(file_names::EnglishNames::new(&data.names)),
    ])
}
