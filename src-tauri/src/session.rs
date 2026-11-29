// What was open last time: a small JSON file of addresses and names, and
// which one you were on. Written on every change; it is a few kilobytes.

use crate::tab::Tab;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, Manager, Runtime};

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Session {
    pub tabs: Vec<SavedTab>,
    pub active: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedTab {
    pub url: String,
    pub title: String,
    #[serde(default)]
    pub pinned: bool,
}

fn path<R: Runtime>(app: &AppHandle<R>) -> Option<PathBuf> {
    app.path().app_data_dir().ok().map(|d| d.join("session.json"))
}

pub fn load<R: Runtime>(app: &AppHandle<R>) -> Session {
    path(app)
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn save<R: Runtime>(app: &AppHandle<R>, tabs: &[Tab], active: Option<u64>) {
    let Some(file) = path(app) else { return };
    let session = Session {
        tabs: tabs
            .iter()
            .map(|t| SavedTab { url: t.url.clone(), title: t.title.clone(), pinned: t.pinned })
            .collect(),
        active: active.and_then(|id| tabs.iter().position(|t| t.id == id)),
    };
    if let Ok(json) = serde_json::to_vec_pretty(&session) {
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        // Write beside it and swap, so a crash mid-write never loses the session.
        let tmp = file.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, &file);
        }
    }
}
