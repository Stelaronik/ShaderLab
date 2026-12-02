# Shader Playground

A browser-based WGSL shader playground built with **Rust**, **wgpu** and **WebAssembly**.
Shaders are compiled and rendered on the GPU through WebGPU — no server, no uploads and no
network requests after the page has loaded.

![Shader Playground screenshot](docs/screenshot.png)

## Features

- **Real WebGPU rendering.** A fullscreen triangle is drawn by wgpu into the canvas; nothing is
  faked with CSS or Canvas2D.
- **21 working examples**, each a complete WGSL module covering basics, procedural geometry,
  fractals, noise and visual effects.
- **Live editor** with WGSL syntax highlighting, line numbers, bracket matching, auto-indent and
  dark theme (CodeMirror 5, bundled locally).
- **Useful uniforms:** resolution, animation time and mouse position.
- **Fast feedback:** `Ctrl+Enter` compiles and runs. Compilation warnings and errors are listed
  with line numbers, and clicking a line jumps to it in the editor.
- **Safe iteration:** a failed compilation leaves the last working pipeline on screen, so the
  preview never turns into a black rectangle.
- **Autosave:** the selected example and the edited source are stored in `localStorage` and
  restored on reload.
- **Shadertoy-style workspace:** the preview is pinned to the left at a fixed size while the editor
  and diagnostics fill the right side. Open the shader library with the **Library** button in the
  top-left corner and close it with the **×**, a click on the dimmed area or `Esc`. The library
  overlays the workspace, so opening it never resizes the preview.
- **Resizable diagnostics:** drag the separator above the problems panel; its height is persisted.
- **Pause / resume**, live time, resolution and FPS readouts.
- **Works offline** after the page has loaded: no CDN fonts, scripts or styles.
- Graceful messages when WebGPU is unavailable or the adapter/device cannot be created.

## Requirements

- A recent desktop browser with **WebGPU** enabled (Chrome, Edge, Firefox or Safari) and hardware
  acceleration turned on. `http://localhost` and `https://` are secure contexts; opening the built
  file through `file://` will not work.
- [Rust](https://rustup.rs/) 1.87 or newer.
- The `wasm32-unknown-unknown` target.
- [Trunk](https://trunkrs.dev/) 0.22.2. A prebuilt binary is the fastest option.

## Quick start

```bash
# 1. Add the WebAssembly target
rustup target add wasm32-unknown-unknown

# 2. Install Trunk (or download a prebuilt binary from GitHub releases)
cargo install trunk --version 0.22.2 --locked

# 3. Serve the app with hot reload at http://127.0.0.1:8080
trunk serve --open
```

Trunk automatically downloads the matching `wasm-bindgen` CLI on the first build. The editor,
CodeMirror and all examples live inside the repository, so no other tooling is required.

## Build

```bash
trunk build             # development build in dist/
trunk build --release   # optimized + wasm-opt build in dist/
trunk serve --release   # serve the optimized build
```

The `dist/` directory is a completely static site. It can be hosted from any static file server,
with one caveat: WebGPU requires a secure context, so use HTTPS or `localhost`.

## Tests

```bash
cargo test
```

The unit tests parse and validate every built-in shader with `naga`, check that example IDs are
unique and assert that the required examples are present.

The renderer and UI are exercised end-to-end in Chromium with WebGPU. All 21 examples are compiled
through the real pipeline, and the test also covers error reporting, reset, pause, search, tabs,
panel resizing and `localStorage` persistence.

## Deploy to GitHub Pages

A ready workflow lives in [`.github/workflows/deploy.yml`](.github/workflows/deploy.yml).

1. Push the repository to GitHub with `main` as the default branch.
2. Open **Settings → Pages** and set **Build and deployment → Source** to **GitHub Actions**.
3. Push to `main` (or run the workflow manually). The workflow builds the release bundle with
   Trunk and publishes `dist/` with the official Pages actions.

`Trunk.toml` sets `public_url = "./"`, so every asset resolves correctly from a project page such
as `https://user.github.io/ShaderLab/` without extra configuration.

To deploy anywhere else, run `trunk build --release` and upload the contents of `dist/`.

## Controls

| Shortcut | Action |
| --- | --- |
| `Ctrl+Enter` / `Cmd+Enter` | Compile and run |
| `Ctrl+S` / `Cmd+S` | Save the current source to `localStorage` |
| `Tab` | Indent |
| `Esc` | Close the shader library |

Use **Library** in the top-left corner to browse all examples. The drawer closes with its **×**
button, with a click on the dimmed background or with `Esc`. **Run** compiles, **Reset** restores
the selected built-in example and **Copy** copies the whole shader source. The library search
filters by title, description, category and ID.

## Shader uniforms

Every example starts with the same prelude, which declares the uniform block and the fullscreen
vertex stage:

```wgsl
struct Uniforms {
    resolution: vec2f, // canvas size in physical pixels
    time: f32,         // seconds since the page started
    _pad0: f32,
    mouse: vec2f,      // pointer position in UV space, origin bottom-left
    _pad1: vec2f,
};

@group(0) @binding(0) var<uniform> u: Uniforms;
```

`u.time` stops advancing while the animation is paused. The mouse position is updated from pointer
movement over the canvas. The Rust side matches this layout exactly with a 32-byte
`#[repr(C)]` struct in [`src/gpu/uniforms.rs`](src/gpu/uniforms.rs).

A shader only needs to provide `fs_main`; the header already provides `vs_main`:

```wgsl
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4f {
    return vec4f(in.uv, 0.5, 1.0);
}
```

## Built-in examples

| Category | Examples |
| --- | --- |
| Basics | Solid Color, RGB Gradient, UV Coordinates, Animated Gradient, Color Interpolation |
| Geometry & Procedural | Circle, Rounded Rectangle, SDF Shapes, Checkerboard, Grid, Voronoi Pattern, Noise, Fractal / Mandelbrot |
| Visual Effects | Plasma, Fire, Water Waves, Neon Glow, Distortion, Glitch, Starfield, Aurora |

Each example is a self-contained WGSL module. The shared prelude lives in
[`src/examples.rs`](src/examples.rs) together with all 21 bodies.

## How it works

```
src/
├── main.rs              wasm entry point
├── app.rs               state, UI wiring, render loop, compilation flow
├── examples.rs          shared WGSL prelude + 21 complete examples + tests
├── gpu/
│   ├── mod.rs
│   ├── renderer.rs      wgpu instance/surface/device, pipelines, frame drawing
│   └── uniforms.rs      32-byte uniform struct shared with WGSL
├── storage.rs           localStorage session and panel sizes
└── ui.rs                small DOM helpers and toast notifications
vendor/
├── codemirror/          CodeMirror 5.65.16 (JS, CSS, addons, clike mode)
└── editor.js            the small Rust ↔ CodeMirror bridge
```

1. `app.rs` initializes the renderer asynchronously, then compiles the current source.
2. `Renderer::compile` creates a shader module, awaits `get_compilation_info()` and checks the
   result before creating a render pipeline inside a WebGPU error scope.
3. On success the new pipeline replaces the old one; on failure the previous pipeline stays
   active and the diagnostics are rendered in the **Problems** tab.
4. A `requestAnimationFrame` loop updates time/uniforms, acquires the current surface texture,
   draws one triangle and presents the frame.
5. Canvas size follows the CSS size and device pixel ratio (clamped to 2× and 4096 px), and the
   surface is reconfigured whenever it changes.
6. Changes in the editor are debounced and persisted to `localStorage`.

Dependencies are pinned in `Cargo.lock`: wgpu 30, wasm-bindgen 0.2.130, web-sys/js-sys 0.3.107.
Trunk is only a build tool and is not part of the deployed bundle.

## Troubleshooting

**“WebGPU is not available in this browser.”**
Use a current Chrome, Edge, Firefox or Safari and enable hardware acceleration. On Linux, WebGPU
may need a recent browser and the appropriate Vulkan drivers. The playground displays this message
instead of failing silently, and the editor remains usable.

**The preview is black or the page reports no adapter.**
Update the GPU driver from the vendor (Intel, AMD or NVIDIA). Integrated GPUs and remote desktops
may need hardware acceleration to be explicitly enabled.

**Clipboard access is denied.**
The Clipboard API requires a secure context and permission. Use `localhost`, HTTPS, or select the
source manually.

**Headless / CI checks.**
Chromium can run WebGPU with software rendering:

```bash
chrome --headless=new --enable-unsafe-webgpu --enable-unsafe-swiftshader \
  --user-data-dir=/tmp/shaderlab-profile http://127.0.0.1:8080/
```

**Opening `dist/index.html` directly.**
Browsers block ES modules, WASM and WebGPU for `file://` URLs. Serve the directory over HTTP
instead (`trunk serve --release` or any static server).

## License

MIT — see [LICENSE](LICENSE).
