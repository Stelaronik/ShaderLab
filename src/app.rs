//! Application state, UI wiring and the render loop.

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{HtmlCanvasElement, HtmlInputElement, KeyboardEvent};

use crate::examples::{self, ShaderExample, EXAMPLES};
use crate::gpu::{Renderer, ShaderError};
use crate::storage;
use crate::ui;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = "ShaderEditorInit")]
    fn js_editor_init(host_id: &str, callback: &js_sys::Function);

    #[wasm_bindgen(js_name = "ShaderEditorSet")]
    fn js_editor_set(value: &str);

    #[wasm_bindgen(js_name = "ShaderEditorRefresh")]
    fn js_editor_refresh();

    #[wasm_bindgen(js_name = "ShaderEditorGotoLine")]
    fn js_editor_goto_line(line: f64);
}

const MIN_SIDEBAR: f64 = 180.0;
const MAX_SIDEBAR: f64 = 460.0;
const MIN_PREVIEW: f64 = 110.0;
const MIN_EDITOR: f64 = 130.0;
const MIN_CONSOLE: f64 = 92.0;

#[derive(Clone, Copy, PartialEq)]
enum DragKind {
    Sidebar,
    Preview,
    Console,
}

#[derive(Clone, Copy)]
enum Severity {
    Error,
    Warning,
}

struct Problem {
    line: Option<u32>,
    severity: Severity,
    message: String,
}

struct App {
    current_id: String,
    source: String,
    pending_source: String,
    search: String,
    renderer: Option<Renderer>,
    gpu_failed: bool,
    compile_pending: bool,
    dirty: bool,
    paused: bool,
    time: f32,
    mouse: [f32; 2],
    last_timestamp: Option<f64>,
    fps_frames: u32,
    fps_since: f64,
    hud_since: f64,
    render_error_shown: bool,
    drag: Option<DragKind>,
    drag_size: f64,
    initial_compile: bool,
}

impl App {
    fn new() -> Self {
        let example = examples::default_example();
        Self {
            current_id: example.id.to_string(),
            source: example.source(),
            pending_source: String::new(),
            search: String::new(),
            renderer: None,
            gpu_failed: false,
            compile_pending: false,
            dirty: false,
            paused: false,
            time: 0.0,
            mouse: [0.5, 0.5],
            last_timestamp: None,
            fps_frames: 0,
            fps_since: 0.0,
            hud_since: 0.0,
            render_error_shown: false,
            drag: None,
            drag_size: 0.0,
            initial_compile: true,
        }
    }

    // ---------------------------------------------------------------- state

    fn load_example(&mut self, id: &str, force: bool) {
        let Some(example) = examples::get(id) else {
            return;
        };
        if !force && id == self.current_id {
            return;
        }

        let source = example.source();
        self.current_id = id.to_string();
        self.source = source.clone();
        self.dirty = false;

        js_editor_set(&source);
        ui::set_hidden("dirty-dot", true);
        ui::set_text("editor-lines", &line_label(&source));
        self.sync_info();
        self.refresh_library();
        storage::save_session(id, &source);
    }

    fn sync_info(&mut self) {
        if let Some(example) = examples::get(&self.current_id) {
            ui::set_text("preview-title", example.title);
            ui::set_text("editor-shader-name", example.title);
            ui::set_text("preview-desc", example.description);
            if let Some(document) = web_sys::window().and_then(|window| window.document()) {
                document.set_title(&format!("{} — Shader Playground", example.title));
            }
        }
    }

    fn refresh_library(&self) {
        let scroll = ui::document()
            .get_element_by_id("library-list")
            .map(|list| list.scroll_top())
            .unwrap_or(0);
        ui::set_html("library-list", &self.library_html());
        if let Some(list) = ui::document().get_element_by_id("library-list") {
            list.set_scroll_top(scroll);
        }
    }

    fn library_html(&self) -> String {
        let query = self.search.trim().to_lowercase();
        let mut html = String::new();
        let mut shown = 0usize;

        for category in examples::categories() {
            let matches: Vec<&'static ShaderExample> = EXAMPLES
                .iter()
                .filter(|example| example.category == category)
                .filter(|example| {
                    query.is_empty()
                        || example.title.to_lowercase().contains(&query)
                        || example.description.to_lowercase().contains(&query)
                        || example.category.to_lowercase().contains(&query)
                        || example.id.contains(&query)
                })
                .collect();

            if matches.is_empty() {
                continue;
            }

            html.push_str("<div class=\"library-group\"><div class=\"library-group-title\">");
            html.push_str(&ui::escape_html(category));
            html.push_str("</div>");

            for example in matches {
                shown += 1;
                let active = if example.id == self.current_id {
                    " is-active"
                } else {
                    ""
                };
                html.push_str(&format!(
                    "<button class=\"library-item{active}\" type=\"button\" data-id=\"{id}\" \
                     title=\"{title}\"><span class=\"library-item-title\">{title}</span>\
                     <span class=\"library-item-desc\">{description}</span></button>",
                    id = example.id,
                    title = ui::escape_html(example.title),
                    description = ui::escape_html(example.description),
                ));
            }

            html.push_str("</div>");
        }

        if shown == 0 {
            html.push_str(
                "<div class=\"library-empty\">No shader matches your search.<br>\
                 Try “noise”, “raymarch” or “basics”.</div>",
            );
        }

        ui::set_text("library-count", &shown.to_string());
        html
    }

    // ------------------------------------------------------------- compiling

    fn finish_compile(
        &mut self,
        result: Result<Vec<String>, ShaderError>,
        elapsed_ms: f64,
    ) -> bool {
        let rerun = self.pending_source != self.source;
        self.compile_pending = false;
        ui::set_button_disabled("btn-run", false);
        ui::set_hidden("canvas-overlay", true);

        match result {
            Ok(warnings) => {
                if !rerun {
                    self.dirty = false;
                    ui::set_hidden("dirty-dot", true);
                    storage::save_session(&self.current_id, &self.source);
                }

                let problems: Vec<Problem> = warnings
                    .iter()
                    .map(|message| Problem {
                        line: parse_line(message),
                        severity: Severity::Warning,
                        message: strip_location(message),
                    })
                    .collect();

                show_success(&problems, elapsed_ms, self.source.lines().count());

                if problems.is_empty() {
                    ui::set_text("status-text", &format!("Compiled in {:.0} ms", elapsed_ms));
                } else {
                    ui::set_text(
                        "status-text",
                        &format!(
                            "Compiled with {} warning{} · {:.0} ms",
                            problems.len(),
                            if problems.len() == 1 { "" } else { "s" },
                            elapsed_ms
                        ),
                    );
                }

                if self.initial_compile {
                    self.initial_compile = false;
                    ui::show_toast("WebGPU ready — shader compiled", false);
                }

                if rerun {
                    ui::set_text("status-text", "Source changed — recompiling…");
                }
            }
            Err(error) => {
                let problems: Vec<Problem> = error
                    .details
                    .iter()
                    .map(|message| Problem {
                        line: parse_line(message),
                        severity: Severity::Error,
                        message: strip_location(message),
                    })
                    .collect();

                show_errors(&error.summary, &problems);
                activate_tab("problems");
                ui::set_text(
                    "status-text",
                    &format!(
                        "{} error{}",
                        problems.len().max(1),
                        if problems.len() == 1 { "" } else { "s" }
                    ),
                );
            }
        }

        rerun
    }

    // ---------------------------------------------------------------- frame

    fn frame(&mut self, timestamp: f64) {
        let delta = match self.last_timestamp {
            Some(previous) => ((timestamp - previous) / 1000.0).clamp(0.0, 0.1),
            None => 0.0,
        };
        self.last_timestamp = Some(timestamp);

        if !self.paused {
            self.time += delta as f32;
        }

        if self.fps_since == 0.0 {
            self.fps_since = timestamp;
        }
        self.fps_frames += 1;
        if timestamp - self.fps_since >= 500.0 {
            let fps = self.fps_frames as f64 * 1000.0 / (timestamp - self.fps_since);
            ui::set_text("fps", &format!("{fps:.0} fps"));
            self.fps_frames = 0;
            self.fps_since = timestamp;
        }

        let mut size = None;
        if let Some(renderer) = self.renderer.as_mut() {
            if let Err(error) = renderer.render(self.time, self.mouse) {
                if !self.render_error_shown {
                    self.render_error_shown = true;
                    ui::set_text("status-text", "Render error");
                    ui::show_toast(&format!("Render error: {error}"), true);
                }
            }
            size = Some(renderer.size());
        }

        if timestamp - self.hud_since >= 120.0 {
            self.hud_since = timestamp;
            ui::set_text("hud-time", &format!("t {:.2}s", self.time));
            if let Some([width, height]) = size {
                let label = format!("{width}×{height}");
                ui::set_text("hud-res", &label);
                ui::set_text("resolution-badge", &label);
            }
        }
    }
}

// -------------------------------------------------------------------- start

pub fn start() {
    let app = Rc::new(RefCell::new(App::new()));

    init_editor(app.clone());
    install_session(app.clone());
    wire_events(app.clone());
    restore_panel_sizes();

    app.borrow_mut().sync_info();
    app.borrow_mut().refresh_library();

    init_gpu(app.clone());
    request_frame_loop(app);
}

fn init_editor(app: Rc<RefCell<App>>) {
    let weak = Rc::downgrade(&app);
    let on_change = Closure::<dyn FnMut(String)>::new(move |value: String| {
        let Some(app) = weak.upgrade() else {
            return;
        };

        {
            let mut state = app.borrow_mut();
            state.source = value.clone();
            state.dirty = true;
        }

        ui::set_hidden("dirty-dot", false);
        ui::set_text("editor-lines", &line_label(&value));

        // Debounced autosave: a few timers may collapse onto the same write,
        // which is harmless because they all persist the latest source.
        let weak_for_save = Rc::downgrade(&app);
        let callback = Closure::once_into_js(move || {
            if let Some(app) = weak_for_save.upgrade() {
                let state = app.borrow();
                storage::save_session(&state.current_id, &state.source);
            }
        });
        if let Ok(callback) = callback.dyn_into::<js_sys::Function>() {
            let _ = ui::window().set_timeout_with_callback_and_timeout_and_arguments_0(
                &callback,
                650,
            );
        }
    });

    js_editor_init(
        "editor-host",
        on_change.as_ref().unchecked_ref::<js_sys::Function>(),
    );
    on_change.forget();

    let state = app.borrow();
    js_editor_set(&state.source);
    ui::set_text("editor-lines", &line_label(&state.source));
}

fn install_session(app: Rc<RefCell<App>>) {
    let Some((id, source)) = storage::load_session() else {
        return;
    };
    let Some(example) = examples::get(&id) else {
        return;
    };

    {
        let mut state = app.borrow_mut();
        state.current_id = id;
        state.source = source.clone();
        state.dirty = source != example.source();
    }

    js_editor_set(&source);
    ui::set_text("editor-lines", &line_label(&source));
    ui::set_hidden("dirty-dot", !app.borrow().dirty);
}

fn init_gpu(app: Rc<RefCell<App>>) {
    let canvas: HtmlCanvasElement = ui::by_id("canvas");

    spawn_local(async move {
        match Renderer::new(canvas).await {
            Ok(renderer) => {
                let adapter = renderer.adapter_name().to_string();
                {
                    let mut state = app.borrow_mut();
                    state.renderer = Some(renderer);
                }

                if let Some(badge) = ui::document().get_element_by_id("gpu-badge") {
                    let class_list = badge.class_list();
                    let _ = class_list.remove_1("is-loading");
                    let _ = class_list.remove_1("is-error");
                    let _ = class_list.add_1("is-ready");
                }
                ui::set_text("gpu-status-text", &shorten(&adapter, 34));
                ui::set_text("status-text", "WebGPU ready — compiling…");

                run_shader(app);
            }
            Err(error) => {
                {
                    let mut state = app.borrow_mut();
                    state.gpu_failed = true;
                    state.compile_pending = false;
                }

                if let Some(badge) = ui::document().get_element_by_id("gpu-badge") {
                    let class_list = badge.class_list();
                    let _ = class_list.remove_1("is-loading");
                    let _ = class_list.remove_1("is-ready");
                    let _ = class_list.add_1("is-error");
                }
                ui::set_text("gpu-status-text", "WebGPU unavailable");
                ui::set_text("status-text", "WebGPU unavailable");
                ui::set_button_disabled("btn-run", true);
                show_overlay("WebGPU is not available", &error, false);
            }
        }
    });
}

fn run_shader(app: Rc<RefCell<App>>) {
    let source = {
        let mut state = app.borrow_mut();
        if state.compile_pending {
            return;
        }
        if state.renderer.is_none() {
            if !state.gpu_failed {
                ui::set_text("status-text", "Waiting for WebGPU…");
            }
            return;
        }

        state.compile_pending = true;
        state.pending_source = state.source.clone();
        ui::set_button_disabled("btn-run", true);
        ui::set_text("status-text", "Compiling…");
        state.source.clone()
    };

    let started = ui::now_ms();

    spawn_local(async move {
        let taken = { app.borrow_mut().renderer.take() };
        let Some(mut renderer) = taken else {
            let mut state = app.borrow_mut();
            state.compile_pending = false;
            ui::set_button_disabled("btn-run", false);
            return;
        };

        let result = renderer.compile(&source).await;
        let elapsed = ui::now_ms() - started;

        let rerun = {
            let mut state = app.borrow_mut();
            state.renderer = Some(renderer);
            state.finish_compile(result, elapsed)
        };

        if rerun {
            run_shader(app.clone());
        }
    });
}

// ------------------------------------------------------------------- events

fn wire_events(app: Rc<RefCell<App>>) {
    // Run / reset / copy.
    {
        let app = app.clone();
        ui::on::<web_sys::MouseEvent>(&ui::element("btn-run"), "click", move |_| {
            run_shader(app.clone());
        });
    }

    {
        let app = app.clone();
        ui::on::<web_sys::MouseEvent>(&ui::element("btn-reset"), "click", move |_| {
            let id = app.borrow().current_id.clone();
            app.borrow_mut().load_example(&id, true);
            ui::show_toast("Example restored", false);
            run_shader(app.clone());
        });
    }

    let app_for_copy = app.clone();
    ui::on::<web_sys::MouseEvent>(&ui::element("btn-copy"), "click", move |_| {
        let source = {
            let state = app_for_copy.borrow();
            state.source.clone()
        };
        spawn_local(async move {
            let promise = ui::window().navigator().clipboard().write_text(&source);
            match JsFuture::from(promise).await {
                Ok(_) => ui::show_toast("Shader source copied", false),
                Err(_) => ui::show_toast("Clipboard access was denied by the browser", true),
            }
        });
    });

    // Pause / resume the animation clock.
    let app_for_pause = app.clone();
    ui::on::<web_sys::MouseEvent>(&ui::element("btn-pause"), "click", move |_| {
        let paused = {
            let mut state = app_for_pause.borrow_mut();
            state.paused = !state.paused;
            state.paused
        };

        ui::set_class("paused-chip", "hidden", !paused);
        if let Some(button) = ui::document().get_element_by_id("btn-pause") {
            if let Ok(Some(icon)) = button.query_selector(".icon-pause") {
                let _ = icon.class_list().toggle_with_force("hidden", paused);
            }
            if let Ok(Some(icon)) = button.query_selector(".icon-play") {
                let _ = icon.class_list().toggle_with_force("hidden", !paused);
            }
            let label = if paused { "Resume animation" } else { "Pause animation" };
            button.set_attribute("title", label).ok();
            button.set_attribute("aria-label", label).ok();
        }
    });

    // Library selection.
    {
        let app = app.clone();
        ui::on::<web_sys::MouseEvent>(&ui::element("library-list"), "click", move |event| {
            let Some(id) = data_attribute(&event, "data-id") else {
                return;
            };
            app.borrow_mut().load_example(&id, false);
            run_shader(app.clone());
            if let Some(body) = ui::document().body() {
                let _ = body.class_list().remove_1("is-sidebar-open");
            }
        });
    }

    // Library search.
    {
        let input: HtmlInputElement = ui::by_id("library-search");
        let input_for_event = input.clone();
        let app_for_search = app.clone();
        ui::on::<web_sys::Event>(&input, "input", move |_| {
            let query = input_for_event.value();
            app_for_search.borrow_mut().search = query;
            app_for_search.borrow().refresh_library();
        });
    }

    // Diagnostics tabs.
    let tabs = ui::document().query_selector_all(".tab").ok();
    if let Some(tabs) = tabs {
        for index in 0..tabs.length() {
            let Some(node) = tabs.item(index) else {
                continue;
            };
            let tab = match node.dyn_into::<web_sys::Element>() {
                Ok(tab) => tab,
                Err(_) => continue,
            };
            let name = tab
                .get_attribute("data-tab")
                .unwrap_or_else(|| "problems".to_string());
            ui::on::<web_sys::MouseEvent>(&tab, "click", move |_| {
                activate_tab(&name);
            });
        }
    }

    // Problem rows jump to the offending line.
    ui::on::<web_sys::MouseEvent>(&ui::element("pane-problems"), "click", move |event| {
        let Some(line) = data_attribute(&event, "data-line") else {
            return;
        };
        if let Ok(line) = line.parse::<f64>() {
            js_editor_goto_line(line);
        }
    });

    ui::on::<web_sys::MouseEvent>(&ui::element("btn-clear"), "click", move |_| {
        ui::set_html(
            "pane-problems",
            "<div class=\"problem-empty\"><span class=\"problem-empty-icon\">✓</span>\
             <span>Problems cleared. Press <strong>Run</strong> to compile again.</span></div>",
        );
        ui::set_hidden("problem-count", true);
        ui::set_text("status-text", "Ready");
    });

    // Mobile library drawer.
    ui::on::<web_sys::MouseEvent>(&ui::element("btn-menu"), "click", move |_| {
        if let Some(body) = ui::document().body() {
            let _ = body.class_list().toggle("is-sidebar-open");
        }
    });

    // Mouse uniform from the canvas.
    {
        let app = app.clone();
        let canvas: HtmlCanvasElement = ui::by_id("canvas");
        let canvas_for_event = canvas.clone();
        ui::on::<web_sys::PointerEvent>(&canvas, "pointermove", move |event| {
            let rect = canvas_for_event.get_bounding_client_rect();
            if rect.width() <= 0.0 || rect.height() <= 0.0 {
                return;
            }
            let x = ((event.client_x() as f64 - rect.left()) / rect.width()).clamp(0.0, 1.0);
            let y =
                1.0 - ((event.client_y() as f64 - rect.top()) / rect.height()).clamp(0.0, 1.0);
            app.borrow_mut().mouse = [x as f32, y as f32];
        });
    }

    // Keyboard shortcuts.
    {
        let app = app.clone();
        ui::on::<KeyboardEvent>(&ui::window(), "keydown", move |event| {
            let key = event.key();
            let modifier = event.ctrl_key() || event.meta_key();

            if modifier && key == "Enter" {
                event.prevent_default();
                run_shader(app.clone());
            } else if modifier && key.eq_ignore_ascii_case("s") {
                event.prevent_default();
                let state = app.borrow();
                storage::save_session(&state.current_id, &state.source);
                drop(state);
                ui::show_toast("Saved in this browser", false);
            } else if key == "Escape" {
                if let Some(body) = ui::document().body() {
                    let _ = body.class_list().remove_1("is-sidebar-open");
                }
            }
        });
    }

    install_splitters(app);
}

fn install_splitters(app: Rc<RefCell<App>>) {
    for (id, kind) in [
        ("split-sidebar", DragKind::Sidebar),
        ("split-preview", DragKind::Preview),
        ("split-console", DragKind::Console),
    ] {
        let app = app.clone();
        ui::on::<web_sys::PointerEvent>(&ui::element(id), "pointerdown", move |event| {
            event.prevent_default();
            let mut state = app.borrow_mut();
            state.drag = Some(kind);
            state.drag_size = 0.0;
            if let Some(body) = ui::document().body() {
                let _ = body.class_list().add_1("is-resizing");
                let _ = body
                    .class_list()
                    .toggle_with_force("is-row-resizing", kind != DragKind::Sidebar);
            }
        });
    }

    {
        let app = app.clone();
        ui::on::<web_sys::PointerEvent>(&ui::window(), "pointermove", move |event| {
            let (kind, size) = {
                let mut state = app.borrow_mut();
                let Some(kind) = state.drag else {
                    return;
                };
                let size = match kind {
                    DragKind::Sidebar => {
                        (event.client_x() as f64).clamp(MIN_SIDEBAR, MAX_SIDEBAR)
                    }
                    DragKind::Preview => {
                        let workspace = ui::element("workspace").get_bounding_client_rect();
                        (event.client_y() as f64 - workspace.top()).clamp(
                            MIN_PREVIEW,
                            (workspace.height() - MIN_EDITOR - MIN_CONSOLE - 10.0).max(MIN_PREVIEW),
                        )
                    }
                    DragKind::Console => {
                        let workspace = ui::element("workspace").get_bounding_client_rect();
                        (workspace.bottom() - event.client_y() as f64).clamp(
                            MIN_CONSOLE,
                            (workspace.height() - MIN_EDITOR - MIN_PREVIEW - 10.0)
                                .max(MIN_CONSOLE),
                        )
                    }
                };
                state.drag_size = size;
                (kind, size)
            };

            match kind {
                DragKind::Sidebar => set_css_var("--sidebar-w", &format!("{size:.0}px")),
                DragKind::Preview => set_css_var("--preview-h", &format!("{size:.0}px")),
                DragKind::Console => set_css_var("--console-h", &format!("{size:.0}px")),
            }
            js_editor_refresh();
        });
    }

    {
        let app = app.clone();
        ui::on::<web_sys::PointerEvent>(&ui::window(), "pointerup", move |_| {
            let (kind, size) = {
                let mut state = app.borrow_mut();
                let Some(kind) = state.drag else {
                    return;
                };
                state.drag = None;
                (kind, state.drag_size)
            };

            if size > 0.0 {
                let name = match kind {
                    DragKind::Sidebar => "sidebar",
                    DragKind::Preview => "preview",
                    DragKind::Console => "console",
                };
                storage::save_panel_size(name, size);
            }

            if let Some(body) = ui::document().body() {
                let _ = body.class_list().remove_1("is-resizing");
                let _ = body.class_list().remove_1("is-row-resizing");
            }
            js_editor_refresh();
        });
    }
}

// --------------------------------------------------------------- rendering

fn request_frame_loop(app: Rc<RefCell<App>>) {
    let holder: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None));
    let holder_for_callback = holder.clone();
    let window = ui::window();
    let window_for_callback = window.clone();

    let callback = Closure::wrap(Box::new(move |timestamp: f64| {
        app.borrow_mut().frame(timestamp);

        let holder = holder_for_callback.clone();
        let borrowed = holder.borrow();
        if let Some(callback) = borrowed.as_ref() {
            let _ = window_for_callback
                .request_animation_frame(callback.as_ref().unchecked_ref::<js_sys::Function>());
        }
    }) as Box<dyn FnMut(f64)>);

    *holder.borrow_mut() = Some(callback);

    let borrowed = holder.borrow();
    if let Some(callback) = borrowed.as_ref() {
        let _ = window.request_animation_frame(callback.as_ref().unchecked_ref::<js_sys::Function>());
    }
}

// ----------------------------------------------------------------- helpers

fn refresh_editor() {
    js_editor_refresh();
}

fn activate_tab(name: &str) {
    if let Ok(tabs) = ui::document().query_selector_all(".tab") {
        for index in 0..tabs.length() {
            if let Some(node) = tabs.item(index) {
                if let Ok(tab) = node.dyn_into::<web_sys::Element>() {
                    let active = tab.get_attribute("data-tab").as_deref() == Some(name);
                    let _ = tab.class_list().toggle_with_force("is-active", active);
                }
            }
        }
    }

    for pane in ["problems", "hints", "about"] {
        ui::set_hidden(&format!("pane-{pane}"), pane != name);
    }
    refresh_editor();
}

fn show_success(warnings: &[Problem], elapsed_ms: f64, lines: usize) {
    let mut html = String::new();

    html.push_str(&format!(
        "<div class=\"problem-success\"><span class=\"status-dot\"></span>\
         Compiled successfully · {lines} line{} · {elapsed_ms:.0} ms</div>",
        if lines == 1 { "" } else { "s" }
    ));

    for warning in warnings {
        html.push_str(&problem_html(warning));
    }

    ui::set_html("pane-problems", &html);
    ui::set_hidden("problem-count", warnings.is_empty());
    if !warnings.is_empty() {
        ui::set_text("problem-count", &warnings.len().to_string());
    }
}

fn show_errors(summary: &str, problems: &[Problem]) {
    let mut html = String::new();
    html.push_str(&format!(
        "<div class=\"problem-empty is-error\"><span class=\"problem-empty-icon\">!</span>\
         <span>{}</span></div>",
        ui::escape_html(summary)
    ));

    for problem in problems {
        html.push_str(&problem_html(problem));
    }

    ui::set_html("pane-problems", &html);
    ui::set_text("problem-count", &problems.len().max(1).to_string());
    ui::set_hidden("problem-count", false);
}

fn problem_html(problem: &Problem) -> String {
    let severity = match problem.severity {
        Severity::Error => "is-error",
        Severity::Warning => "is-warning",
    };
    let label = match problem.line {
        Some(line) => format!("line {line}"),
        None => match problem.severity {
            Severity::Error => "error".to_string(),
            Severity::Warning => "warning".to_string(),
        },
    };
    let line_attribute = problem
        .line
        .map(|line| format!(" data-line=\"{line}\""))
        .unwrap_or_default();
    let title = problem
        .line
        .map(|line| format!("Jump to line {line}"))
        .unwrap_or_else(|| "Shader message".to_string());

    format!(
        "<div class=\"problem {severity}\"{line_attribute} title=\"{title}\">\
         <span class=\"problem-severity\">{label}</span>\
         <span class=\"problem-message\">{message}</span></div>",
        message = ui::escape_html(&problem.message),
    )
}

fn parse_line(message: &str) -> Option<u32> {
    let rest = message.strip_prefix("line ")?;
    let digits: String = rest.chars().take_while(|character| character.is_ascii_digit()).collect();
    digits.parse().ok()
}

fn strip_location(message: &str) -> String {
    let Some(rest) = message.strip_prefix("line ") else {
        return message.to_string();
    };
    match rest.find(": ") {
        Some(index) => rest[index + 2..].to_string(),
        None => message.to_string(),
    }
}

fn line_label(source: &str) -> String {
    let lines = source.lines().count().max(1);
    format!("{lines} line{}", if lines == 1 { "" } else { "s" })
}

fn shorten(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        return value.to_string();
    }
    let mut result: String = value.chars().take(max.saturating_sub(1)).collect();
    result.push('…');
    result
}

fn data_attribute(event: &web_sys::MouseEvent, name: &str) -> Option<String> {
    let target = event.target()?;
    let target = target.dyn_into::<web_sys::Element>().ok()?;
    let selector = format!("[{name}]");
    let element = target.closest(&selector).ok().flatten()?;
    element.get_attribute(name)
}

fn set_css_var(name: &str, value: &str) {
    if let Some(root) = ui::document().document_element() {
        if let Ok(root) = root.dyn_into::<web_sys::HtmlElement>() {
            root.style().set_property(name, value).ok();
        }
    }
}

fn restore_panel_sizes() {
    if let Some(width) = storage::load_panel_size("sidebar") {
        let width = width.clamp(MIN_SIDEBAR, MAX_SIDEBAR);
        set_css_var("--sidebar-w", &format!("{width:.0}px"));
    }
    if let Some(height) = storage::load_panel_size("preview") {
        let height = height.max(MIN_PREVIEW);
        set_css_var("--preview-h", &format!("{height:.0}px"));
    }
    if let Some(height) = storage::load_panel_size("console") {
        let height = height.max(MIN_CONSOLE);
        set_css_var("--console-h", &format!("{height:.0}px"));
    }
}

fn show_overlay(title: &str, message: &str, spinner: bool) {
    ui::set_text("overlay-title", title);
    ui::set_text("overlay-message", message);
    ui::set_class("overlay-spinner", "hidden", !spinner);
    ui::set_hidden("canvas-overlay", false);
}
