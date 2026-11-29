// One tab: what it shows and how awake it is. The webview itself is looked
// up by label (`tab-<id>`) when needed, so a tab with no webview is just
// these few fields.

use serde::Serialize;
use std::time::Instant;

/// How awake a tab is. See lifecycle.rs for when it moves between them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Restored from the session, or opened in the background. No webview.
    Unloaded,
    /// On screen.
    Awake,
    /// Another tab is in front. Webview hidden, memory target set to low.
    Hidden,
    /// Hidden a while. Scripts and timers frozen; WebView2 may drop memory.
    Suspended,
    /// Hidden a long while. Webview closed; only the fields below are kept.
    Asleep,
}

impl State {
    pub fn has_webview(self) -> bool {
        matches!(self, State::Awake | State::Hidden | State::Suspended)
    }
}

#[derive(Debug, Clone)]
pub struct Tab {
    pub id: u64,
    pub url: String,
    pub title: String,
    pub pinned: bool,
    pub state: State,
    /// When it last left the screen. None while on screen or without a webview.
    pub hidden_since: Option<Instant>,
}

impl Tab {
    pub fn new(id: u64, url: String, title: String, pinned: bool) -> Self {
        Tab { id, url, title, pinned, state: State::Unloaded, hidden_since: None }
    }
}

pub fn label(id: u64) -> String {
    format!("tab-{id}")
}

/// What the interface is told about a tab.
#[derive(Debug, Clone, Serialize)]
pub struct TabView {
    pub id: u64,
    pub url: String,
    pub title: String,
    pub pinned: bool,
    pub state: State,
}

impl From<&Tab> for TabView {
    fn from(t: &Tab) -> Self {
        TabView { id: t.id, url: t.url.clone(), title: t.title.clone(), pinned: t.pinned, state: t.state }
    }
}
