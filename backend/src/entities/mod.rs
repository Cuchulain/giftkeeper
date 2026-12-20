//! Syncable entities: descriptors, validation and the generic CRUD engine.

pub mod defs;
pub mod engine;
pub mod validate;

pub use defs::{EntityDef, EntityKind};
pub use engine::Rec;
