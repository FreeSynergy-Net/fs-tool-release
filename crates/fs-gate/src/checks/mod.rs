//! Pattern: Strategy (module list: one file per check object).

mod bare_primitive;
mod data_only_crate;
mod data_source_words;
mod decision_shape;
mod enum_identity;
mod extends_something;
mod frozen_dependency;
mod generated_file;
mod hand_record_handler;
mod implementations;
mod judgement;
mod kind_in_host;
mod kit_run;
mod one_decision_place;
mod pattern_line;
mod pattern_sites;
mod pointer_crate;
mod reachable;
mod sealed_constructor;
mod sealed_forms;
mod sealed_never;

pub use bare_primitive::NoBarePrimitive;
pub use data_only_crate::DataOnlyCrate;
pub use data_source_words::DataSourceWords;
pub use decision_shape::DecisionShape;
pub use extends_something::ExtendsSomething;
pub use frozen_dependency::FrozenDependency;
pub use generated_file::GeneratedFile;
pub use hand_record_handler::HandRecordHandler;
pub use kind_in_host::KindInHost;
pub use kit_run::KitRun;
pub use one_decision_place::OneDecisionPlace;
pub use pattern_line::PatternLine;
pub use pointer_crate::PointerCrate;
pub use sealed_constructor::{OutsideAllow, Sealed, SealedConstructor};
