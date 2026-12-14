//! Pattern: Specification (the data sets a program needs, `[[data]]`: listed in the catalog, version is x.y.z, name unique).

use crate::error::Coded;
use crate::form::is_semver;
use crate::model::Blueprint;
use crate::rules::Rule;
use crate::sink::Sink;

pub(crate) fn data_sets(s: &mut Sink, bp: &Blueprint) {
    s.unique("data", bp.data.iter().map(|d| d.name.as_str()));
    for d in &bp.data {
        if !s.catalog.data_known(&d.kind, &d.name) {
            s.rule(
                Rule::ExistingOnly,
                Coded::new("data-unknown")
                    .with("name", d.name.as_str())
                    .with("kind", d.kind.as_str()),
            );
        }
        if !is_semver(&d.version) {
            s.err(
                Coded::new("semver-invalid")
                    .with("key", format!("{}.version", d.name))
                    .with("found", d.version.as_str()),
            );
        }
    }
}
