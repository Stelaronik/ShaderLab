#[cfg(target_arch = "wasm32")]
mod app;
mod examples;
#[cfg(target_arch = "wasm32")]
mod gpu;
#[cfg(target_arch = "wasm32")]
mod storage;
#[cfg(target_arch = "wasm32")]
mod ui;

#[cfg(target_arch = "wasm32")]
fn main() {
    console_error_panic_hook::set_once();
    app::start();
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    eprintln!(
        "Shader Playground is a WebAssembly application.\n\
         Serve it with `trunk serve --open` and open the printed URL in a WebGPU-capable browser."
    );
}
