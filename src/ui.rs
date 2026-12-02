//! Thin DOM helpers used by the application layer.

use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::{Document, Element, HtmlButtonElement, Window};

pub fn window() -> Window {
    web_sys::window().expect("Shader Playground requires a browser window")
}

pub fn document() -> Document {
    window().document().expect("the document is unavailable")
}

pub fn by_id<T: JsCast>(id: &str) -> T {
    document()
        .get_element_by_id(id)
        .unwrap_or_else(|| panic!("missing element #{id}"))
        .dyn_into::<T>()
        .unwrap_or_else(|_| panic!("element #{id} has an unexpected type"))
}

pub fn element(id: &str) -> Element {
    by_id::<Element>(id)
}

pub fn set_text(id: &str, text: &str) {
    element(id).set_text_content(Some(text));
}

pub fn set_html(id: &str, html: &str) {
    element(id).set_inner_html(html);
}

pub fn set_hidden(id: &str, hidden: bool) {
    if let Some(element) = document().get_element_by_id(id) {
        let _ = element.class_list().toggle_with_force("hidden", hidden);
    }
}

pub fn set_class(id: &str, class: &str, enabled: bool) {
    if let Some(element) = document().get_element_by_id(id) {
        let _ = element.class_list().toggle_with_force(class, enabled);
    }
}

pub fn set_button_disabled(id: &str, disabled: bool) {
    if let Some(element) = document().get_element_by_id(id) {
        if let Ok(button) = element.dyn_into::<HtmlButtonElement>() {
            button.set_disabled(disabled);
        }
    }
}

/// Registers a typed DOM listener. The closure lives for the lifetime of the
/// page (the DOM keeps a reference to it).
pub fn on<E: JsCast>(
    target: &impl JsCast,
    event_name: &str,
    mut handler: impl FnMut(E) + 'static,
) {
    let closure = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
        if let Ok(event) = event.dyn_into::<E>() {
            handler(event);
        }
    });

    let target: &web_sys::EventTarget = target.unchecked_ref();
    let _ = target.add_event_listener_with_callback(
        event_name,
        closure.as_ref().unchecked_ref::<js_sys::Function>(),
    );
    closure.forget();
}

pub fn escape_html(value: &str) -> String {
    let mut result = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '&' => result.push_str("&amp;"),
            '<' => result.push_str("&lt;"),
            '>' => result.push_str("&gt;"),
            '"' => result.push_str("&quot;"),
            '\'' => result.push_str("&#39;"),
            _ => result.push(character),
        }
    }
    result
}

pub fn show_toast(message: &str, is_error: bool) {
    let toast = element("toast");
    let _ = toast.class_list().toggle_with_force("is-error", is_error);
    set_text("toast-message", message);

    let _ = toast.class_list().remove_1("is-visible");
    // Force a style flush so repeated toasts replay the transition.
    let _ = toast.get_bounding_client_rect();
    let _ = toast.class_list().add_1("is-visible");

    let toast_for_timeout = toast.clone();
    let callback = Closure::once_into_js(move || {
        let _ = toast_for_timeout.class_list().remove_1("is-visible");
    });
    if let Ok(callback) = callback.dyn_into::<js_sys::Function>() {
        let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(&callback, 2300);
    }
}

pub fn now_ms() -> f64 {
    window()
        .performance()
        .map(|performance| performance.now())
        .unwrap_or(0.0)
}
