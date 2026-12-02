//! The built-in shader library.
//!
//! Every example is a complete WGSL module: the shared header declares the
//! uniform block and the fullscreen-triangle vertex stage, while the body
//! provides `fs_main`. Both are concatenated by [`ShaderExample::source`], so
//! the editor always shows the exact code that is sent to the GPU.

/// Shared WGSL prelude shown at the top of every example.
pub const HEADER: &str = r#"// Shader Playground — fullscreen WGSL shader
// Uniforms:
//   u.resolution — canvas size in physical pixels
//   u.time       — seconds since start
//   u.mouse      — pointer position in UV space (0..1)
struct Uniforms {
    resolution: vec2f,
    time: f32,
    _pad0: f32,
    mouse: vec2f,
    _pad1: vec2f,
};

@group(0) @binding(0) var<uniform> u: Uniforms;

struct VertexOutput {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
};

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    // One oversized triangle covering the whole viewport.
    var positions = array<vec2f, 3>(
        vec2f(-1.0, -1.0),
        vec2f( 3.0, -1.0),
        vec2f(-1.0,  3.0),
    );

    var out: VertexOutput;
    out.position = vec4f(positions[vertex_index], 0.0, 1.0);
    out.uv = positions[vertex_index] * 0.5 + 0.5;
    return out;
}

fn saturate(x: f32) -> f32 {
    return clamp(x, 0.0, 1.0);
}

fn hash21(p: vec2f) -> f32 {
    var p3 = fract(vec3f(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn hash22(p: vec2f) -> vec2f {
    let q = vec2f(dot(p, vec2f(127.1, 311.7)), dot(p, vec2f(269.5, 183.3)));
    return fract(sin(q) * 43758.5453);
}

fn rot2(angle: f32) -> mat2x2f {
    let c = cos(angle);
    let s = sin(angle);
    return mat2x2f(c, -s, s, c);
}

fn palette(t: f32) -> vec3f {
    return 0.5 + 0.5 * cos(6.28318530718 * (vec3f(1.0, 1.0, 1.0) * t + vec3f(0.0, 0.33, 0.67)));
}
"#;

/// A curated, fully working shader example.
#[derive(Clone, Copy)]
pub struct ShaderExample {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub category: &'static str,
    body: &'static str,
}

impl ShaderExample {
    /// Complete WGSL source as shown in the editor.
    pub fn source(&self) -> String {
        format!("{HEADER}\n{}", self.body.trim())
    }
}

pub const BASICS: &str = "Basics";
pub const GEOMETRY: &str = "Geometry & Procedural";
pub const EFFECTS: &str = "Visual Effects";

macro_rules! example {
    ($id:literal, $title:literal, $description:literal, $category:expr, $body:literal) => {
        ShaderExample {
            id: $id,
            title: $title,
            description: $description,
            category: $category,
            body: $body,
        }
    };
}

pub const EXAMPLES: &[ShaderExample] = &[
    example!(
        "solid-color",
        "Solid Color",
        "The smallest possible fragment shader: return one constant color.",
        BASICS,
        r#"
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4f {
    // A calm blue. Try changing the values!
    return vec4f(0.24, 0.66, 0.98, 1.0);
}
"#
    ),
    example!(
        "rgb-gradient",
        "RGB Gradient",
        "Map UV coordinates and time directly onto the red, green and blue channels.",
        BASICS,
        r#"
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4f {
    let red = in.uv.x;
    let green = in.uv.y;
    let blue = 0.5 + 0.5 * sin(u.time);
    return vec4f(red, green, blue, 1.0);
}
"#
    ),
    example!(
        "uv-coordinates",
        "UV Coordinates",
        "Visualize the 0..1 UV space with a coordinate grid and center axes.",
        BASICS,
        r#"
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4f {
    let uv = in.uv;
    var color = vec3f(uv, 0.65);

    // Anti-aliased 8x8 grid using screen-space derivatives.
    let p = uv * 8.0;
    let g = abs(fract(p - 0.5) - 0.5) / fwidth(p);
    let grid = 1.0 - min(min(g.x, g.y), 1.0);
    color = mix(color, vec3f(0.95), grid * 0.45);

    // Highlight the two center axes.
    let axes = smoothstep(0.0025, 0.0, abs(uv.x - 0.5))
             + smoothstep(0.0025, 0.0, abs(uv.y - 0.5));
    color += vec3f(0.25, 0.55, 1.0) * axes;

    return vec4f(color, 1.0);
}
"#
    ),
    example!(
        "animated-gradient",
        "Animated Gradient",
        "Three interfering sine waves produce a slow, smooth color drift.",
        BASICS,
        r#"
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4f {
    let t = u.time * 0.4;
    let a = 0.5 + 0.5 * sin(in.uv.x * 4.0 + t);
    let b = 0.5 + 0.5 * cos(in.uv.y * 5.0 - t * 1.3);
    let c = 0.5 + 0.5 * sin((in.uv.x + in.uv.y) * 3.0 + t * 0.7);

    let color = vec3f(a, b, c);
    return vec4f(color * color, 1.0);
}
"#
    ),
    example!(
        "color-interpolation",
        "Color Interpolation",
        "Bilinear interpolation between four corner colors with mix().",
        BASICS,
        r#"
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4f {
    let c00 = vec3f(0.08, 0.10, 0.22); // bottom left
    let c10 = vec3f(0.95, 0.30, 0.45); // bottom right
    let c01 = vec3f(0.15, 0.75, 0.72); // top left
    let c11 = vec3f(1.00, 0.85, 0.35); // top right

    let bottom = mix(c00, c10, in.uv.x);
    let top    = mix(c01, c11, in.uv.x);
    var color  = mix(bottom, top, in.uv.y);

    // A soft pulse keeps the example alive without hiding the interpolation.
    let pulse = 0.85 + 0.15 * sin(u.time * 1.5);
    color *= pulse;

    // Gentle vignette to frame the gradient.
    let d = length(in.uv - 0.5);
    color *= smoothstep(0.8, 0.25, d);
    return vec4f(color, 1.0);
}
"#
    ),
    example!(
        "circle",
        "Circle",
        "Signed distance field of a circle with a glowing outline.",
        GEOMETRY,
        r#"
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4f {
    let aspect = u.resolution.x / u.resolution.y;
    let p = (in.uv - 0.5) * vec2f(aspect, 1.0);

    let d = length(p) - 0.30;
    let fill = 1.0 - smoothstep(-0.003, 0.003, d);
    let ring = smoothstep(0.015, 0.0, abs(d)) * 0.9;
    let glow = exp(-abs(d) * 20.0) * 0.35;

    let background = vec3f(0.035, 0.045, 0.07)
                   + vec3f(0.02, 0.03, 0.06) * (1.0 - in.uv.y);

    let color = background
              + fill * vec3f(0.22, 0.58, 1.0)
              + ring * vec3f(0.75, 0.90, 1.0)
              + glow * vec3f(0.15, 0.45, 1.0);
    return vec4f(color, 1.0);
}
"#
    ),
    example!(
        "rounded-rectangle",
        "Rounded Rectangle",
        "Rounded box SDF with anti-aliased edges and an animated corner radius.",
        GEOMETRY,
        r#"
fn sd_round_box(p: vec2f, half_size: vec2f, radius: f32) -> f32 {
    let q = abs(p) - half_size + radius;
    return length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - radius;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4f {
    let aspect = u.resolution.x / u.resolution.y;
    let p = (in.uv - 0.5) * vec2f(aspect, 1.0);

    let radius = 0.06 + 0.03 * sin(u.time * 0.8);
    let d = sd_round_box(p, vec2f(0.38, 0.25), radius);

    let fill = 1.0 - smoothstep(-0.004, 0.004, d);
    let border = smoothstep(0.012, 0.0, abs(d)) * 0.85;
    let glow = exp(-max(d, 0.0) * 14.0) * 0.22;

    let gradient = mix(vec3f(0.95, 0.35, 0.55), vec3f(0.25, 0.55, 1.0), in.uv.x);
    let background = vec3f(0.03, 0.035, 0.055);

    let color = background + fill * gradient + border * vec3f(1.0) + glow * gradient;
    return vec4f(color, 1.0);
}
"#
    ),
    example!(
        "sdf-shapes",
        "SDF Shapes",
        "Circle and box SDFs combined with a smooth minimum.",
        GEOMETRY,
        r#"
fn sd_circle(p: vec2f, radius: f32) -> f32 {
    return length(p) - radius;
}

fn sd_box(p: vec2f, half_size: vec2f) -> f32 {
    let q = abs(p) - half_size;
    return length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0);
}

fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4f {
    let aspect = u.resolution.x / u.resolution.y;
    let p = (in.uv - 0.5) * vec2f(aspect, 1.0);
    let t = u.time * 0.45;

    let circle = sd_circle(rot2(t) * (p - vec2f(-0.26, 0.06)), 0.23);
    let box = sd_box(rot2(-t) * (p - vec2f(0.24, -0.04)), vec2f(0.21, 0.21));
    let d = smin(circle, box, 0.13);

    let shape = 1.0 - smoothstep(-0.004, 0.004, d);
    let outline = smoothstep(0.010, 0.0, abs(d)) * 0.9;
    let glow = exp(-max(d, 0.0) * 16.0) * 0.22;

    let fill = mix(vec3f(0.2, 0.85, 0.75), vec3f(0.55, 0.35, 1.0), in.uv.x);
    let background = vec3f(0.03, 0.035, 0.06) + 0.02 * sin(in.uv * 20.0).x;

    let color = background + shape * fill + outline * vec3f(1.0) + glow * fill;
    return vec4f(color, 1.0);
}
"#
    ),
    example!(
        "checkerboard",
        "Checkerboard",
        "Anti-aliased checker pattern with a diagonal color wash.",
        GEOMETRY,
        r#"
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4f {
    let p = in.uv * 9.0;

    // Smooth the checker edges using screen-space derivatives.
    let width = fwidth(p.x) + fwidth(p.y) + 0.0001;
    let a = smoothstep(0.5 - width, 0.5 + width, fract(p.x));
    let b = smoothstep(0.5 - width, 0.5 + width, fract(p.y));
    let checker = abs(a - b);

    let dark  = vec3f(0.045, 0.055, 0.085);
    let light = vec3f(0.72, 0.80, 0.95);
    var color = mix(dark, light, checker);

    // Diagonal tint so the pattern is easier to read.
    color *= mix(vec3f(0.75, 0.85, 1.0), vec3f(1.0, 0.85, 0.75), in.uv.x * 0.6 + in.uv.y * 0.4);

    return vec4f(color, 1.0);
}
"#
    ),
    example!(
        "grid",
        "Grid",
        "A technical grid with minor lines, major lines and a radial glow.",
        GEOMETRY,
        r#"
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4f {
    let aspect = u.resolution.x / u.resolution.y;
    let p = (in.uv - 0.5) * vec2f(aspect, 1.0) * 10.0;

    let minor_g = abs(fract(p - 0.5) - 0.5) / fwidth(p);
    let minor = 1.0 - min(min(minor_g.x, minor_g.y), 1.0);

    let major_p = p * 0.2;
    let major_g = abs(fract(major_p - 0.5) - 0.5) / fwidth(major_p);
    let major = 1.0 - min(min(major_g.x, major_g.y), 1.0);

    let radial = exp(-length(p) * 0.16) * 0.5;
    var color = vec3f(0.025, 0.035, 0.055);
    color += vec3f(0.10, 0.25, 0.42) * minor * 0.55;
    color += vec3f(0.35, 0.75, 1.0) * major * 0.8;
    color += vec3f(0.08, 0.18, 0.35) * radial;

    return vec4f(color, 1.0);
}
"#
    ),
    example!(
        "voronoi",
        "Voronoi Pattern",
        "Animated Voronoi cells with distance-based edges and colored sites.",
        GEOMETRY,
        r#"
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4f {
    let aspect = u.resolution.x / u.resolution.y;
    let p = (in.uv - 0.5) * vec2f(aspect, 1.0) * 6.0 + vec2f(12.0, 7.0);
    let cell = floor(p);
    let local = fract(p);

    var f1 = 8.0;
    var f2 = 8.0;
    var id = vec2f(0.0);

    for (var y: i32 = -1; y <= 1; y = y + 1) {
        for (var x: i32 = -1; x <= 1; x = x + 1) {
            let offset = vec2f(f32(x), f32(y));
            let site = cell + offset;
            var jitter = hash22(site);
            // Slow breathing animation of each site.
            jitter = 0.5 + 0.45 * sin(u.time * 0.7 + jitter * 6.2831853);
            let r = offset + jitter - local;
            let d = length(r);
            if (d < f1) {
                f2 = f1;
                f1 = d;
                id = site;
            } else if (d < f2) {
                f2 = d;
            }
        }
    }

    let edge = smoothstep(0.0, 0.09, f2 - f1);
    let tint = palette(hash21(id) * 0.85 + 0.05);
    let glow = exp(-f1 * 8.0) * 0.35;
    let background = vec3f(0.025, 0.03, 0.05);

    var color = mix(tint * 0.55, background, edge);
    color += tint * glow;
    color += vec3f(0.25, 0.55, 0.9) * smoothstep(0.035, 0.0, f2 - f1) * 0.8;

    return vec4f(color, 1.0);
}
"#
    ),
    example!(
        "noise",
        "Noise",
        "Value noise, five-octave fBm and domain warping colored by a cosine palette.",
        GEOMETRY,
        r#"
fn value_noise(p: vec2f) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);

    let a = hash21(i);
    let b = hash21(i + vec2f(1.0, 0.0));
    let c = hash21(i + vec2f(0.0, 1.0));
    let d = hash21(i + vec2f(1.0, 1.0));

    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fbm(p: vec2f) -> f32 {
    var value = 0.0;
    var amplitude = 0.5;
    var point = p;
    for (var i = 0; i < 5; i = i + 1) {
        value += amplitude * value_noise(point);
        point = point * 2.03 + vec2f(17.0, 9.0);
        amplitude *= 0.5;
    }
    return value;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4f {
    let aspect = u.resolution.x / u.resolution.y;
    var p = (in.uv - 0.5) * vec2f(aspect, 1.0);

    // Domain warping creates soft, cloudy structures.
    let warp = vec2f(
        fbm(p * 2.0 + vec2f(0.0, u.time * 0.15)),
        fbm(p * 2.0 + vec2f(5.2, 1.3 + u.time * 0.12))
    );
    let n = fbm(p * 3.0 + warp * 1.8);

    let color = palette(n * 0.9 + u.time * 0.03);
    let shaded = color * (0.35 + 0.9 * n);
    return vec4f(shaded, 1.0);
}
"#
    ),
    example!(
        "mandelbrot",
        "Fractal / Mandelbrot",
        "The Mandelbrot set with smooth iteration coloring and a slow zoom.",
        GEOMETRY,
        r#"
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4f {
    let aspect = u.resolution.x / u.resolution.y;
    let zoom = 1.0 + 0.28 * (0.5 + 0.5 * sin(u.time * 0.11));
    let c = (in.uv - 0.5) * vec2f(aspect, 1.0) * (2.7 / zoom) + vec2f(-0.65, 0.0);

    var z = vec2f(0.0);
    var iterations = 0.0;
    var escaped = false;

    for (var i: i32 = 0; i < 110; i = i + 1) {
        z = vec2f(z.x * z.x - z.y * z.y, 2.0 * z.x * z.y) + c;
        if (dot(z, z) > 64.0) {
            iterations = f32(i);
            escaped = true;
            break;
        }
    }

    var color = vec3f(0.015, 0.02, 0.045);
    if (escaped) {
        // Smooth escape time removes banding.
        let smooth_iter = iterations + 1.0 - log2(log2(dot(z, z)));
        let t = smooth_iter * 0.028;
        color = palette(t + 0.15);
        color *= 0.55 + 0.45 * cos(t * 6.0);
    } else {
        // Interior: deep navy glow.
        color += vec3f(0.02, 0.04, 0.09);
    }

    return vec4f(color, 1.0);
}
"#
    ),
    example!(
        "plasma",
        "Plasma",
        "The classic plasma effect: four sine fields summed and mapped to a palette.",
        EFFECTS,
        r#"
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4f {
    let aspect = u.resolution.x / u.resolution.y;
    let p = (in.uv - 0.5) * vec2f(aspect, 1.0);
    let t = u.time * 0.7;

    let v = sin(p.x * 8.0 + t)
          + sin(p.y * 7.0 - t * 1.3)
          + sin((p.x + p.y) * 6.0 + t * 0.7)
          + sin(length(p * 3.0) - t * 2.0);

    let shade = 0.5 + 0.5 * sin(v * 1.4);
    let color = palette(shade + u.time * 0.04);
    return vec4f(color * (0.55 + 0.65 * shade), 1.0);
}
"#
    ),
    example!(
        "fire",
        "Fire",
        "Layered fBm noise shaped into rising flames with a hot core.",
        EFFECTS,
        r#"
fn noise2(p: vec2f) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2f(1.0, 0.0));
    let c = hash21(i + vec2f(0.0, 1.0));
    let d = hash21(i + vec2f(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fbm2(p: vec2f) -> f32 {
    var value = 0.0;
    var amplitude = 0.5;
    var point = p;
    for (var i = 0; i < 5; i = i + 1) {
        value += amplitude * noise2(point);
        point = point * 2.07 + vec2f(13.0, 7.0);
        amplitude *= 0.5;
    }
    return value;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4f {
    let uv = in.uv;
    let t = u.time;

    // Wind: shift the noise horizontally with height and with the mouse.
    let wind = (u.mouse.x - 0.5) * 0.35;
    let p = vec2f(uv.x * 3.0 + wind * uv.y, uv.y * 2.5 - t * 1.7);
    let turbulence = fbm2(p * vec2f(2.2, 1.7));

    let body = smoothstep(0.0, 0.9, (1.0 - uv.y) * 1.35 + turbulence * 0.95 - 0.18);
    let flame = pow(body, 2.0);
    let core = pow(body, 6.0);

    var color = mix(vec3f(0.015, 0.01, 0.02), vec3f(0.85, 0.16, 0.02), flame);
    color = mix(color, vec3f(1.0, 0.75, 0.22), core * 0.8);
    color += vec3f(0.9, 0.25, 0.03) * pow(body, 3.0) * 0.35;

    // A few embers above the flames.
    let ember = step(0.985, hash21(floor(uv * vec2f(180.0, 90.0)) + floor(t * 2.0)));
    color += vec3f(1.0, 0.35, 0.05) * ember * smoothstep(0.35, 1.0, uv.y);

    return vec4f(color, 1.0);
}
"#
    ),
    example!(
        "water-waves",
        "Water Waves",
        "Interfering sine waves with caustic highlights and a deep-water gradient.",
        EFFECTS,
        r#"
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4f {
    let aspect = u.resolution.x / u.resolution.y;
    let p = (in.uv - 0.5) * vec2f(aspect, 1.0);
    let t = u.time;

    let wave_a = sin(p.x * 10.0 + t * 1.3);
    let wave_b = sin(p.y * 13.0 - t * 1.1);
    let wave_c = sin((p.x + p.y) * 8.0 + t * 0.8);
    let wave_d = sin(length(p * vec2f(1.5, 1.0)) * 18.0 - t * 2.2);
    let height = (wave_a + wave_b + wave_c + wave_d) * 0.25;

    let depth = smoothstep(-0.6, 0.9, height) * 0.5 + 0.5;
    let deep = vec3f(0.015, 0.06, 0.16);
    let shallow = vec3f(0.04, 0.45, 0.62);
    var color = mix(deep, shallow, depth);

    let caustic = pow(abs(sin(height * 9.0 + t * 1.5)), 10.0);
    color += vec3f(0.55, 0.95, 1.0) * caustic * 0.55;

    let sparkle = pow(max(0.0, sin(height * 20.0 + p.x * 12.0 + t * 2.0)), 24.0);
    color += vec3f(0.9, 1.0, 1.0) * sparkle * 0.5;

    // Soft vignette.
    color *= smoothstep(1.1, 0.35, length(p));
    return vec4f(color, 1.0);
}
"#
    ),
    example!(
        "neon-glow",
        "Neon Glow",
        "A pulsing neon ring with an additive glow and radial light rays.",
        EFFECTS,
        r#"
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4f {
    let aspect = u.resolution.x / u.resolution.y;
    let p = (in.uv - 0.5) * vec2f(aspect, 1.0);
    let r = length(p);
    let a = atan2(p.y, p.x);

    let pulse = 0.5 + 0.5 * sin(u.time * 2.0);
    let radius = 0.24 + 0.012 * sin(a * 5.0 + u.time * 1.6) + 0.008 * pulse;
    let d = abs(r - radius);

    let core = exp(-d * 110.0);
    let glow = exp(-d * 22.0) * (0.4 + 0.2 * pulse);
    let halo = exp(-abs(r - radius) * 6.0) * 0.07;

    let rays = pow(max(0.0, sin(a * 22.0 + u.time * 0.8)), 24.0)
             * exp(-abs(r - 0.38) * 12.0) * 0.6;

    var color = vec3f(0.012, 0.004, 0.03);
    color += vec3f(0.75, 0.35, 1.0) * core * 1.6;
    color += vec3f(1.0, 0.12, 0.55) * glow;
    color += vec3f(0.25, 0.55, 1.0) * halo;
    color += vec3f(0.35, 0.75, 1.0) * rays;

    return vec4f(color, 1.0);
}
"#
    ),
    example!(
        "distortion",
        "Distortion",
        "Rings warped by fBm noise, with the mouse acting as a magnifying lens.",
        EFFECTS,
        r#"
fn vnoise(p: vec2f) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2f(1.0, 0.0));
    let c = hash21(i + vec2f(0.0, 1.0));
    let d = hash21(i + vec2f(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fbm3(p: vec2f) -> f32 {
    var value = 0.0;
    var amplitude = 0.5;
    var point = p;
    for (var i = 0; i < 4; i = i + 1) {
        value += amplitude * vnoise(point);
        point = point * 2.11 + vec2f(9.0, 21.0);
        amplitude *= 0.5;
    }
    return value;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4f {
    let aspect = u.resolution.x / u.resolution.y;
    let p = (in.uv - 0.5) * vec2f(aspect, 1.0);
    let mouse = (u.mouse - 0.5) * vec2f(aspect, 1.0);

    let n = fbm3(p * 3.0 + vec2f(u.time * 0.12, u.time * 0.07));
    let lens = exp(-length(p - mouse) * 4.0);

    var warped = p;
    warped += vec2f(cos(p.y * 7.0 + u.time), sin(p.x * 7.0 - u.time * 0.8)) * 0.05;
    warped += (n - 0.5) * (0.18 + lens * 0.22);

    let rings = 0.5 + 0.5 * sin(length(warped) * 46.0 - u.time * 2.5);
    let stripes = 0.5 + 0.5 * sin(warped.y * 18.0 + n * 8.0);
    let color = palette(rings * 0.55 + n * 0.35 + stripes * 0.15 + u.time * 0.02);

    let vignette = smoothstep(0.95, 0.35, length(p));
    return vec4f(color * vignette, 1.0);
}
"#
    ),
    example!(
        "glitch",
        "Glitch",
        "Block displacement, RGB channel split and scanlines driven by time.",
        EFFECTS,
        r#"
fn glitch_pattern(p: vec2f) -> vec3f {
    let bars = 0.5 + 0.5 * sin(p.x * 55.0 + sin(p.y * 23.0) * 2.5);
    let fine = 0.5 + 0.5 * sin(p.y * 90.0 - p.x * 12.0);
    return vec3f(bars * 0.8, bars * 0.4 + fine * 0.15, 1.0 - bars * 0.55);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4f {
    let uv = in.uv;
    let tick = floor(u.time * 14.0);
    let block = floor(uv.y * 28.0);

    let noise = hash21(vec2f(block * 1.7, tick * 0.9));
    let shift = select(0.0, (hash21(vec2f(block, tick + 17.0)) - 0.5) * 0.22, noise > 0.8);

    let split = 0.004 + 0.006 * step(0.92, noise);
    let sampled = glitch_pattern(uv + vec2f(shift, 0.0));
    let red = glitch_pattern(uv + vec2f(shift + split, 0.0)).r;
    let blue = glitch_pattern(uv + vec2f(shift - split, 0.0)).b;

    var color = vec3f(red, sampled.g, blue);
    let scanline = 0.88 + 0.12 * sin(uv.y * u.resolution.y * 1.4);
    color *= scanline;

    // Occasional bright tear line.
    let tear = step(0.985, hash21(vec2f(tick, 4.2)));
    let tear_line = smoothstep(0.004, 0.0, abs(uv.y - hash21(vec2f(tick, 8.4))));
    color += vec3f(0.7, 0.9, 1.0) * tear * tear_line * 2.0;

    return vec4f(color, 1.0);
}
"#
    ),
    example!(
        "starfield",
        "Starfield",
        "Three parallax star layers, a nebula and mouse-driven motion.",
        EFFECTS,
        r#"
fn star_layer(p: vec2f, density: f32, threshold: f32, t: f32) -> f32 {
    let cell = floor(p * density);
    let local = fract(p * density) - 0.5;
    let h = hash21(cell);
    let offset = (hash22(cell) - 0.5) * 0.65;
    let twinkle = 0.45 + 0.55 * sin(t * 2.0 + h * 6.2831853);
    let d = length(local - offset);
    return smoothstep(0.07, 0.0, d) * step(threshold, h) * twinkle;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4f {
    let aspect = u.resolution.x / u.resolution.y;
    let parallax = (u.mouse - 0.5) * vec2f(aspect, 1.0) * 0.12;
    let p = (in.uv - 0.5) * vec2f(aspect, 1.0) + parallax;

    // Deep space gradient.
    var color = mix(vec3f(0.005, 0.01, 0.03), vec3f(0.035, 0.02, 0.09), in.uv.y);

    // Faint nebula clouds.
    let n = 0.5 + 0.5 * sin(p.x * 6.0 + sin(p.y * 4.0 + u.time * 0.1) * 2.0);
    color += vec3f(0.10, 0.06, 0.22) * pow(n, 3.0) * 0.6;

    let t = u.time;
    let far = star_layer(p + vec2f(t * 0.002, 0.0), 26.0, 0.72, t * 0.7);
    let mid = star_layer(p + vec2f(t * 0.005, 0.0), 18.0, 0.78, t + 1.7);
    let near = star_layer(p + vec2f(t * 0.011, 0.0), 12.0, 0.84, t * 1.3 + 3.0);

    color += vec3f(0.55, 0.7, 1.0) * far * 0.55;
    color += vec3f(0.85, 0.9, 1.0) * mid * 0.8;
    color += vec3f(1.0, 0.95, 0.85) * near * 1.2;

    return vec4f(color, 1.0);
}
"#
    ),
    example!(
        "aurora",
        "Aurora",
        "Layered fBm curtains in green, teal and violet over a starry sky.",
        EFFECTS,
        r#"
fn anoise(p: vec2f) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2f(1.0, 0.0));
    let c = hash21(i + vec2f(0.0, 1.0));
    let d = hash21(i + vec2f(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn afbm(p: vec2f) -> f32 {
    var value = 0.0;
    var amplitude = 0.5;
    var point = p;
    for (var i = 0; i < 5; i = i + 1) {
        value += amplitude * anoise(point);
        point = point * 2.05 + vec2f(11.0, 5.0);
        amplitude *= 0.5;
    }
    return value;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4f {
    let aspect = u.resolution.x / u.resolution.y;
    let p = (in.uv - 0.5) * vec2f(aspect, 1.0);

    // Night sky.
    var color = mix(vec3f(0.004, 0.008, 0.025), vec3f(0.02, 0.035, 0.075), in.uv.y);

    // Sparse stars.
    let star_cell = floor(in.uv * vec2f(220.0, 130.0));
    let star_hash = hash21(star_cell);
    let star = smoothstep(0.985, 1.0, star_hash)
             * smoothstep(0.8, 0.2, length(fract(in.uv * vec2f(220.0, 130.0)) - 0.5));
    color += vec3f(0.85, 0.92, 1.0) * star;

    // Three additive aurora curtains.
    for (var i = 0; i < 4; i = i + 1) {
        let fi = f32(i);
        let drift = u.time * (0.15 + fi * 0.03);
        let shape = afbm(vec2f(p.x * 1.6 + fi * 4.7 + drift, p.y * 3.0));

        let center = 0.42 + 0.22 * shape + fi * 0.045;
        let band = exp(-24.0 * (in.uv.y - center) * (in.uv.y - center));
        let veil = band * (0.35 + 0.65 * shape);

        let tint_a = vec3f(0.08, 0.95, 0.55);
        let tint_b = vec3f(0.15, 0.55, 0.95);
        let tint_c = vec3f(0.65, 0.25, 0.95);
        let tint = mix(mix(tint_a, tint_b, fi * 0.33), tint_c, fi * 0.22);

        color += tint * veil * (0.42 / (1.0 + fi * 0.35));
    }

    // Horizon glow.
    color += vec3f(0.05, 0.16, 0.12) * smoothstep(0.45, 0.0, in.uv.y);

    let vignette = smoothstep(1.05, 0.35, length(p));
    return vec4f(color * vignette, 1.0);
}
"#
    ),
];

pub fn get(id: &str) -> Option<&'static ShaderExample> {
    EXAMPLES.iter().find(|example| example.id == id)
}

pub fn default_example() -> &'static ShaderExample {
    get("plasma").unwrap_or(&EXAMPLES[0])
}

pub fn categories() -> Vec<&'static str> {
    let mut categories = Vec::new();
    for example in EXAMPLES {
        if !categories.contains(&example.category) {
            categories.push(example.category);
        }
    }
    categories
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_example_is_valid_wgsl() {
        for example in EXAMPLES {
            let source = example.source();
            let module = naga::front::wgsl::parse_str(&source)
                .unwrap_or_else(|error| panic!("{} does not parse: {error}", example.id));

            let mut validator = naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::all(),
            );
            validator
                .validate(&module)
                .unwrap_or_else(|error| panic!("{} does not validate: {error:?}", example.id));

            assert!(
                module.entry_points.iter().any(|entry| entry.name == "vs_main"),
                "{} is missing vs_main",
                example.id
            );
            assert!(
                module.entry_points.iter().any(|entry| entry.name == "fs_main"),
                "{} is missing fs_main",
                example.id
            );
        }
    }

    #[test]
    fn example_ids_are_unique() {
        for (index, example) in EXAMPLES.iter().enumerate() {
            assert!(
                !EXAMPLES[..index].iter().any(|other| other.id == example.id),
                "duplicate id {}",
                example.id
            );
        }
    }

    #[test]
    fn required_examples_are_present() {
        let required = [
            "solid-color",
            "rgb-gradient",
            "uv-coordinates",
            "animated-gradient",
            "color-interpolation",
            "circle",
            "rounded-rectangle",
            "sdf-shapes",
            "checkerboard",
            "grid",
            "voronoi",
            "noise",
            "mandelbrot",
            "plasma",
            "fire",
            "water-waves",
            "neon-glow",
            "distortion",
            "glitch",
            "starfield",
            "aurora",
        ];
        for id in required {
            assert!(get(id).is_some(), "missing example {id}");
        }
    }
}
