//! NetWars Client — Presentation Shell and Vector Rendering Engine.

pub mod audio;
pub mod bot;
pub mod camera;
pub mod classic_menu;
pub mod classic_models;
pub mod draw;
pub mod effects;
pub mod engine;
#[cfg(feature = "gui")]
pub mod gui;
pub mod hud;
pub mod input;
pub mod line;
pub mod menu;
pub mod mesh;
pub mod mission_flow;
pub mod polygon;
pub mod postgame;
pub mod postgame_controls;
pub mod scores;
pub mod session;
pub mod spatial;
pub mod spatial_controls;
#[cfg(feature = "gui")]
pub mod spatial_gui;
