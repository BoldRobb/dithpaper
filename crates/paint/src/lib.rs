//! Painting on the graphics card with Direct2D. The painter comes from Smooth, where it draws for the compositor of Windows;
//! here it draws on any surface of Direct3D, next to pictures the shader has made.
pub mod gfx;
pub mod painter;
pub mod reading;

pub use gfx::Gfx;
pub use painter::{Align, Bitmap, Painter, TextStyle};
