use bytemuck::{Pod, Zeroable};

/// Data layout must match `struct Uniforms` in the WGSL prelude.
///
/// ```wgsl
/// struct Uniforms {
///     resolution: vec2f, // offset 0
///     time: f32,         // offset 8
///     _pad0: f32,        // offset 12
///     mouse: vec2f,      // offset 16
///     _pad1: vec2f,      // offset 24
/// };
/// ```
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Uniforms {
    pub resolution: [f32; 2],
    pub time: f32,
    pub _pad0: f32,
    pub mouse: [f32; 2],
    pub _pad1: [f32; 2],
}

impl Uniforms {
    pub fn new(width: u32, height: u32, time: f32, mouse: [f32; 2]) -> Self {
        Self {
            resolution: [width as f32, height as f32],
            time,
            _pad0: 0.0,
            mouse,
            _pad1: [0.0; 2],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniform_buffer_is_32_bytes_and_16_byte_aligned() {
        assert_eq!(std::mem::size_of::<Uniforms>(), 32);
        assert_eq!(std::mem::align_of::<Uniforms>(), 4);
    }
}
