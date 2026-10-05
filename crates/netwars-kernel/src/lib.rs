//! NetWars gameplay kernel.
//!
//! This crate is extracted to Lean by Charon/Aeneas. It must stay inside the
//! supported subset: no heap, no panics, no floats, no closures, and no trait
//! objects, and no control transfer between nested loop levels.
#![no_std]
#![forbid(unsafe_code)]

pub mod bam;
pub mod fx;
pub mod sintable;
pub mod store;
pub mod step;
pub mod types;