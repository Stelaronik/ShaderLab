//! GPU-side code: wgpu initialization, shader compilation and drawing.

mod renderer;
mod uniforms;

pub use renderer::{Renderer, ShaderError};
pub use uniforms::Uniforms;
