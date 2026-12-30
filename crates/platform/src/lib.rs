//! Everything the program asks of Windows, one module per feature. Nothing here knows about the interface.
pub mod desktop;
pub mod ear;
pub mod install;
pub mod programs;
pub mod screens;
pub mod tray;
pub mod util;

pub use windows::core::{Error, Result};
