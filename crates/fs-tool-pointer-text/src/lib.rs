//! Pattern: Template Method + Specification (the text of one pointer member and the data it comes from: ONE definition, written by `fs-release check-pointers --write`,
//! compared by that gate and by the package-level semver skip of the registry index gate; nobody keeps a second copy or a pattern of it).

mod map;
mod retired;
mod retired_wave;
mod rules;
mod text;

pub use map::{Map, Pair, PointerData};
pub use retired::{RetiredNames, RETIRED_FILE};
pub use retired_wave::{parse_wave, WaveRow, RETIRED_WAVE_FILE};
pub use rules::{PointerRules, MAP_FILE};
pub use text::{expected, HEADER};
