// Every choice in Settings, in one small file. Each field has a default, so
// a file from an older version, or none at all, still reads.

use serde::{Deserialize, Serialize};
use std::sync::{Mutex, OnceLock};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    // Look
    pub theme: String,        // system | light | dark
    pub accent: String,       // any CSS colour; spaces may override it
    pub glass: bool,          // glass behind the column (Windows 11)
    pub glass_style: String,  // acrylic (frosted) | mica (subtle)
    pub density: String,      // comfortable | compact
    pub corners: String,      // rounded | square
    pub font: String,         // system | serif | mono
    pub new_tab_look: String, // plain | gradient | dots
    pub show_close_buttons: bool,
    pub show_controls: bool, // back / forward / reload above the field

    // Layout
    pub layout: String, // side | sidetop | pagebar | arc | top | island
    pub column_width: f64,
    pub column_right: bool,
    pub folded: bool,
    pub page_inset: bool,

    // Browsing
    pub search_engine: String, // duckduckgo | google | bing | brave | startpage | ecosia | kagi | custom
    pub custom_search: String, // with %s where the words go
    pub region: String,        // auto (from Windows) | a language-country tag like de-LU
    pub https_first: bool,
    pub adblock: bool,
    pub dark_pages: bool,
    pub save_passwords: bool, // ask "Save password?" after signing in
    pub fill_passwords: bool, // fill saved passwords on sign-in pages
    pub offer_cards: bool,    // offer saved cards on payment forms
    pub tab_previews: bool,   // a picture card when you hover a tab
    pub battery_saver: bool,  // on battery: tabs sleep sooner, no animations
    pub sync_folder: String,  // folder for seek-sync.json (OneDrive...), empty = no sync
    pub sync_history: bool,   // also sync history
    pub island_autohide: bool, // Island layout: the dock tucks away when not used
    pub switch_to_link_tabs: bool, // a link opened in a new tab comes to the front
    pub restore_session: bool,
    pub page_zoom: f64,       // 50..200, percent, for every page
    pub clear_history_on_exit: bool,

    // Tabs
    pub sleep_pace: String,     // sooner | normal | later | never
    pub close_old_tabs: String, // never | 12h | 24h | 7d | 30d
    pub new_tab_position: String, // next | end

    // New tab and Claude
    pub show_shortcuts: bool,
    pub show_claude_button: bool,
    pub ai_window: bool,
    pub youtube_windowed: bool,
    pub smooth_tracks: bool,
    pub claude_beside: bool, // Claude opens beside the page (split) or as its own tab
    pub claude_url: String,
    pub claude_control: bool, // let the Claude app see and use Seek's tabs (control.rs)
    pub agents_own_space: bool, // AI agents (Claude, Codex...) open and work in their own space, in the background
    pub agent_cursor: bool, // show a cursor on the page where the agent clicks and types (control.rs)
    pub upload_folders: Vec<String>, // folders agents may upload files from (upload_file, upload.rs)
    pub ai_choice: String, // "Your AI" (ask.rs): claude-code, codex, gemini, claude-web, chatgpt...; "" = first found
    pub ai_model: String,  // model for a command-line agent ("" = its default)
    pub agents_auto_approve: bool, // when connecting an agent, also tell it not to ask before each Seek step (agents.rs)
    pub asked_default: bool, // the one-time "make Seek your default browser?" was answered
    pub asked_claude_plugin: bool, // "Don't ask again" (or set up) on the Seek plugin for Claude card

    // Updates and downloads
    pub auto_update: bool,
    pub ask_where_to_save: bool,

    // Tabs: switch on double-click instead of a single click
    pub double_click_tabs: bool,
    /// The welcome tour last finished for this version ("" = never: show it).
    pub onboarding_done: String,

    // Music
    pub music_service: String,     // spotify | applemusic | youtubemusic | soundcloud
    pub pause_other_tabs: bool,    // a tab starting sound pauses the others
    pub pause_other_apps: bool,    // ...and Spotify / Apple Music desktop apps (Windows media sessions)
    pub resume_other_apps: bool,   // play those again when Seek goes quiet
    pub music_soft_skip: bool,     // skipping in Now playing fades the music app out and in
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            // New users start in Light; existing settings files keep their choice.
            theme: "light".into(),
            accent: "#5b6cff".into(),
            glass: false,
            glass_style: "acrylic".into(),
            density: "comfortable".into(),
            corners: "rounded".into(),
            font: "system".into(),
            new_tab_look: "gradient".into(),
            show_close_buttons: true,
            show_controls: true,
            layout: "side".into(),
            column_width: 260.0,
            column_right: false,
            folded: false,
            page_inset: true,
            search_engine: "google".into(),
            custom_search: String::new(),
            region: "auto".into(),
            https_first: true,
            adblock: true,
            dark_pages: false,
            save_passwords: true,
            fill_passwords: true,
            offer_cards: true,
            tab_previews: true,
            battery_saver: true,
            sync_folder: String::new(),
            sync_history: false,
            island_autohide: true,
            switch_to_link_tabs: false,
            restore_session: true,
            page_zoom: 100.0,
            clear_history_on_exit: false,
            sleep_pace: "normal".into(),
            close_old_tabs: "never".into(),
            new_tab_position: "next".into(),
            show_shortcuts: true,
            show_claude_button: true,
            ai_window: false,
            youtube_windowed: true,
            smooth_tracks: true,
            claude_beside: true,
            claude_url: "https://claude.ai/new".into(),
            claude_control: false,
            agents_own_space: true,
            agent_cursor: true,
            upload_folders: vec![],
            agents_auto_approve: true,
            ai_choice: String::new(),
            ai_model: String::new(),
            asked_default: false,
            asked_claude_plugin: false,
            auto_update: true,
            ask_where_to_save: false,
            double_click_tabs: false,
            onboarding_done: String::new(),
            music_service: "spotify".into(),
            pause_other_tabs: true,
            pause_other_apps: true,
            resume_other_apps: true,
            music_soft_skip: true,
        }
    }
}

impl Settings {
    /// The search address, with your country and language for the engines
    /// that take them (otherwise Google may answer for the wrong region).
    pub fn search_url(&self) -> String {
        let url = self.plain_search_url();
        if self.search_engine == "custom" { url } else { crate::region::localize_search(&self.search_engine, url, &self.region) }
    }

    fn plain_search_url(&self) -> String {
        match self.search_engine.as_str() {
            "duckduckgo" => "https://duckduckgo.com/?q=%s".into(),
            "bing" => "https://www.bing.com/search?q=%s".into(),
            "brave" => "https://search.brave.com/search?q=%s".into(),
            "startpage" => "https://www.startpage.com/do/search?q=%s".into(),
            "ecosia" => "https://www.ecosia.org/search?q=%s".into(),
            "kagi" => "https://kagi.com/search?q=%s".into(),
            "custom" if self.custom_search.contains("%s") => self.custom_search.clone(),
            _ => "https://www.google.com/search?q=%s".into(),
        }
    }

    /// The column's width: compact makes the default one narrower (for small
    /// screens like 1366 x 768); a width you set yourself stays.
    pub fn column(&self) -> f64 {
        if self.density == "compact" && (self.column_width - 260.0).abs() < 0.5 { 224.0 } else { self.column_width }
    }

    /// (suspend after, sleep after) in seconds; None means never.
    pub fn pace(&self) -> Option<(u64, u64)> {
        match self.sleep_pace.as_str() {
            "never" => None,
            // Freezing is instant to undo, so it comes early; sleep (reload) later.
            "sooner" => Some((30, 5 * 60)),
            "later" => Some((15 * 60, 2 * 60 * 60)),
            // 1.2: freeze after 1 min (was 2), sleep after 15 min (was 30).
            _ => Some((60, 15 * 60)),
        }
    }

    pub fn close_after_secs(&self) -> Option<u64> {
        match self.close_old_tabs.as_str() {
            "12h" => Some(12 * 3600),
            "24h" => Some(24 * 3600),
            "7d" => Some(7 * 24 * 3600),
            "30d" => Some(30 * 24 * 3600),
            _ => None,
        }
    }
}

static SETTINGS: OnceLock<Mutex<Settings>> = OnceLock::new();
const FILE: &str = "settings.json";

fn cell() -> &'static Mutex<Settings> {
    SETTINGS.get_or_init(|| Mutex::new(crate::store::load(FILE)))
}

pub fn get() -> Settings {
    cell().lock().unwrap().clone()
}

/// Applies a partial update from the Settings page and saves it.
pub fn update(patch: serde_json::Value) -> Settings {
    let mut s = cell().lock().unwrap();
    let mut value = serde_json::to_value(&*s).unwrap_or_default();
    if let (Some(target), Some(changes)) = (value.as_object_mut(), patch.as_object()) {
        for (k, v) in changes {
            target.insert(k.clone(), v.clone());
        }
    }
    if let Ok(next) = serde_json::from_value::<Settings>(value) {
        *s = next;
    }
    s.column_width = s.column_width.clamp(180.0, 420.0);
    s.page_zoom = s.page_zoom.clamp(50.0, 200.0);
    crate::store::save(FILE, &*s);
    s.clone()
}
