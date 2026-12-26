//! Pattern: none (named limits of the input and the output, and the reason codes of every refusal; each limit is refused, never cut).
//!
//! The limits follow the object host that reads the result: a sheet and a sample file are at most 1 MiB each there, so the make step
//! never writes a file the host would refuse for its size.

/// The most bytes of the module sheet (`catalog/commands.json`) the make step reads: 1 MiB, the sheet limit of the object host.
pub const SHEET_TEXT_MAX: usize = 1 << 20;

/// The most bytes of one program description (the file that holds `[sample]` and `[[source]]`) the make step reads: 1 MiB.
pub const DESCRIPTION_TEXT_MAX: usize = 1 << 20;

/// The most sample wishes (`[[sample.set]]` rows for this module, over all descriptions) one make step takes.
pub const WISHES_MAX: usize = 64;

/// The most records of one kind in the written file (the sum of every wish of that kind); a wish that asks for more is refused.
pub const RECORDS_PER_KIND_MAX: usize = 200;

/// The most bytes of the written `samples.toml`: 1 MiB, the sample file limit of the object host.
pub const OUTPUT_MAX: usize = 1 << 20;

/// The most bytes of one file a sample record names (`{ file = ".." }` in `samples/`): 8 MiB, the limit of the object host.
pub const SAMPLE_FILE_MAX: u64 = 8 << 20;

/// The number of records a wish without `count` asks for (the default of the generator of sample records).
pub const DEFAULT_COUNT: u32 = 8;

/// The reason codes of [`crate::MakeError`]: one word each, stable, never a sentence.
pub mod reason {
    /// The sheet is bigger than [`super::SHEET_TEXT_MAX`].
    pub const SHEET_TOO_LARGE: &str = "samples.sheet-too-large";
    /// The sheet is no catalog the reader of the host accepts.
    pub const SHEET_UNREADABLE: &str = "samples.sheet-unreadable";
    /// A description is bigger than [`super::DESCRIPTION_TEXT_MAX`].
    pub const DESCRIPTION_TOO_LARGE: &str = "samples.description-too-large";
    /// A description is no TOML, or its `[sample]` or `[[source]]` has a value of the wrong shape.
    pub const DESCRIPTION_SHAPE: &str = "samples.description-shape";
    /// A key of `[sample]` or of a `[[sample.set]]` row is not known.
    pub const WISH_UNKNOWN: &str = "samples.wish-unknown-key";
    /// A wish names a source the description does not have, or a type no kind of the sheet has.
    pub const WISH_KIND: &str = "samples.wish-kind";
    /// More wishes than [`super::WISHES_MAX`].
    pub const TOO_MANY_WISHES: &str = "samples.too-many-wishes";
    /// More records of one kind than [`super::RECORDS_PER_KIND_MAX`].
    pub const TOO_MANY_RECORDS: &str = "samples.too-many-records";
    /// The maker of records gave more records than the wish asked for.
    pub const MORE_THAN_WISHED: &str = "samples.more-than-wished";
    /// No generator of sample records is wired in yet.
    pub const NO_GENERATOR: &str = "samples.no-generator";
    /// A record names a field its kind does not have, or the reserved `id`.
    pub const FIELD_UNKNOWN: &str = "samples.field-unknown";
    /// A record sets a field only the host writes.
    pub const FIELD_READ_ONLY: &str = "samples.field-read-only";
    /// A file name with a slash, a backslash or `..` (it could point out of `samples/`).
    pub const FILE_NAME: &str = "samples.file-name";
    /// A record lacks a required field (the host refuses an incomplete record).
    pub const REQUIRED_MISSING: &str = "samples.required-missing";
    /// A value does not fit its field (several values in a single field, a word that is no choice of the field).
    pub const VALUE_SHAPE: &str = "samples.value-shape";
    /// Two records of one kind have the same id.
    pub const ID_TWICE: &str = "samples.id-twice";
    /// The written file is bigger than [`super::OUTPUT_MAX`].
    pub const OUTPUT_TOO_LARGE: &str = "samples.output-too-large";
}
