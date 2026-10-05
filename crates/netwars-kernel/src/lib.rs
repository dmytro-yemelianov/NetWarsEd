//! NetWars gameplay kernel.
//!
//! This crate is extracted to Lean by Charon/Aeneas. It must stay inside the
//! supported subset: no heap, no panics, no floats, no closures, and no trait
//! objects, and no control transfer between nested loop levels.
#![no_std]
#![forbid(unsafe_code)]
#![allow(clippy::manual_range_contains, clippy::manual_div_ceil)]

pub mod bam;
pub mod fx;
pub mod sintable;
pub mod step;
pub mod store;
pub mod types;
