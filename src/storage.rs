//! Small LocalStorage wrapper. All failures are non-fatal: private browsing
//! modes and disabled storage simply disable persistence.

use web_sys::Storage;

const SESSION_ID: &str = "shaderlab.session.id";
const SESSION_SOURCE: &str = "shaderlab.session.source";
const PANEL_PREFIX: &str = "shaderlab.panel.";

fn storage() -> Option<Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

pub fn load_session() -> Option<(String, String)> {
    let storage = storage()?;
    let id = storage.get_item(SESSION_ID).ok().flatten()?;
    let source = storage.get_item(SESSION_SOURCE).ok().flatten()?;
    if id.is_empty() || source.is_empty() {
        return None;
    }
    Some((id, source))
}

pub fn save_session(id: &str, source: &str) {
    if let Some(storage) = storage() {
        let _ = storage.set_item(SESSION_ID, id);
        let _ = storage.set_item(SESSION_SOURCE, source);
    }
}

pub fn load_panel_size(name: &str) -> Option<f64> {
    storage()?
        .get_item(&format!("{PANEL_PREFIX}{name}"))
        .ok()
        .flatten()?
        .parse::<f64>()
        .ok()
}

pub fn save_panel_size(name: &str, value: f64) {
    if let Some(storage) = storage() {
        let _ = storage.set_item(&format!("{PANEL_PREFIX}{name}"), &format!("{value:.0}"));
    }
}
