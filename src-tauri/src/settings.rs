// Every choice in Settings, in one small file. Each field has a default, so
// a file from an older version, or none at all, still reads.

use serde::{Deserialize, Serialize};
use std::sync::{Mutex, OnceLock};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    // Look
    pub theme: String,        // system | light | dark | time
    pub accent: String,       // any CSS colour; spaces may override it
    pub glass: bool,          // glass behind the column (Windows 11)
    pub glass_style: String,  // acrylic (frosted) | mica (subtle)
    pub liquid_glass: bool,   // menus, search and the new tab as liquid glass (ui/liquid.js)
    pub holiday: String,      // auto (by date) | christmas | newyear | off (ui/holiday.js)
    pub holiday_colors: bool, // the holiday's accent and frame colours over your own
    pub liquid_style: String, // clear | balanced | frosted
    pub liquid_shade: String, // bright | deep
    pub liquid_bend: f64,     // how much its edge bends: 0..100
    pub density: String,      // comfortable | compact | roomy
    pub corners: String,      // rounded | square | custom
    pub font: String,         // system | serif | mono | custom
    pub new_tab_look: String, // plain | gradient | dots | aurora | sunset | paper | own | image
    pub show_close_buttons: bool,
    pub show_controls: bool, // back / forward / reload above the field

    // Appearance (ui/look.js turns these into the interface's colours and sizes).
    // An empty string means "Seek's own".
    pub dark_from: String,   // theme "time": dark from this time, "19:00"
    pub light_from: String,  // ...and light again from this one
    pub accent_mode: String, // space (each space its colour) | one (accent everywhere)
    pub bg_light: String,
    pub bg_dark: String,
    pub fg_light: String,
    pub fg_dark: String,
    pub icon_color: String,
    pub gradient: bool,
    pub gradient_from: String,
    pub gradient_to: String,
    pub gradient_angle: f64,
    pub tint: f64,        // percent of Seek's usual tint, 0..400
    pub see_through: f64, // glass: 0..100
    pub blur: f64,        // behind menus and the command bar, px
    pub corner_radius: f64,
    pub font_name: String, // font "custom": an installed font
    pub font_size: f64,
    pub glow: f64,             // a neon edge in the accent colour, 0..100
    pub frame_pattern: String, // none | dots | grid | lines | stars | waves
    pub nt_from: String,       // new_tab_look "own": its two colours
    pub nt_to: String,
    pub skin: String,          // the skin that's on (skins.rs), "" = none

    // Layout
    pub layout: String, // side | sidetop | pagebar | arc | top | island
    pub column_width: f64,
    pub column_right: bool,
    pub folded: bool,
    pub page_inset: bool,
    pub minimalist: bool,
    pub bar_autohide: bool, // the top bar tucks away, like the folded column
    pub bar_height: f64,
    pub center_address: bool,
    pub island_top: bool,
    pub toolbar_top: Vec<String>, // button names; both empty = Seek's own arrangement
    pub toolbar_bottom: Vec<String>,
    pub hidden_parts: Vec<String>,
    /// Edit mode: where each part sits and its size, per layout (ui/arrange.js,
    /// which also checks every name and number in it before using it).
    pub arrange: serde_json::Value,

    // Tab looks
    pub tab_width: f64,  // top bar: the widest a tab gets
    pub tab_height: f64, // 0 = follows density
    pub tab_shape: String, // rounded | pill | square | underline | classic
    pub tab_animations: bool,
    pub preview_delay: f64, // ms
    pub preview_picture: bool,
    pub close_button: String, // always | hover | active | never ("" = show_close_buttons)
    pub pin_style: String,    // tiles | icons | rows
    pub active_style: String, // card | fill | flat | outline | underline
    pub icon_tabs: bool,
    pub new_tab_button: String, // default | after | bottom | hidden
    pub group_style: String,    // dot | fill

    // Browsing
    pub search_engine: String, // duckduckgo | google | bing | brave | startpage | ecosia | kagi | custom
    pub custom_search: String, // with %s where the words go
    pub region: String,        // auto (from Windows) | a language-country tag like de-LU
    pub https_first: bool,
    pub adblock: bool,
    pub dark_pages: bool,
    pub save_passwords: bool, // ask "Save password?" after signing in
    pub fill_passwords: bool, // fill saved passwords on sign-in pages
    pub ask_owner: bool, // Windows Hello before showing a password or card (owner.rs)
    pub offer_cards: bool,    // offer saved cards on payment forms
    pub tab_previews: bool,   // a picture card when you hover a tab
    pub battery_saver: bool,  // on battery: tabs sleep sooner, no animations
    pub sync_folder: String,  // folder for seek-sync.json (OneDrive...), empty = no sync
    pub sync_history: bool,   // also sync history
    pub island_autohide: bool, // Island layout: the dock tucks away when not used
    pub switch_to_link_tabs: bool, // a link opened in a new tab comes to the front
    pub group_link_tabs: bool, // ...and forms a tab group with the page it's from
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
    pub ai_open: String,   // where Ctrl+J opens the AI chat (assistant.rs): window | compact | docked
    pub ai_toggle: bool,   // Ctrl+J again hides its window (the side panel always does)
    pub ai_on_top: bool,   // its window stays above others
    pub ai_resume: bool,   // it opens on the last chat, not a new one
    pub ai_dock_width: f64, // the side panel's width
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
    pub asked_chatgpt_plugin: bool,

    // Discord Rich Presence (discord.rs): others see it, so off until asked for
    pub discord_presence: bool,
    pub discord_sites: bool,  // names well-known sites, else only "Browsing the web"
    pub discord_titles: bool, // ...and the video or game on them

    // Updates and downloads
    pub auto_update: bool,
    pub ask_where_to_save: bool,
    pub ext_dev: bool, // developer mode in Settings > Extensions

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
            liquid_glass: cfg!(windows), // WebKit can't bend what's behind: off there
            holiday: "auto".into(),
            holiday_colors: true,
            liquid_style: "balanced".into(),
            liquid_shade: "bright".into(),
            liquid_bend: 80.0,
            density: "comfortable".into(),
            corners: "rounded".into(),
            font: "system".into(),
            new_tab_look: "gradient".into(),
            show_close_buttons: true,
            show_controls: true,
            dark_from: "19:00".into(),
            light_from: "07:00".into(),
            accent_mode: "space".into(),
            bg_light: String::new(),
            bg_dark: String::new(),
            fg_light: String::new(),
            fg_dark: String::new(),
            icon_color: String::new(),
            gradient: false,
            gradient_from: String::new(),
            gradient_to: String::new(),
            gradient_angle: 160.0,
            tint: 100.0,
            see_through: 55.0,
            blur: 0.0,
            corner_radius: 10.0,
            font_name: String::new(),
            font_size: 13.0,
            glow: 0.0,
            frame_pattern: "none".into(),
            nt_from: String::new(),
            nt_to: String::new(),
            skin: String::new(),
            layout: "side".into(),
            column_width: 260.0,
            column_right: false,
            folded: false,
            page_inset: true,
            minimalist: false,
            bar_autohide: false,
            bar_height: 46.0,
            center_address: false,
            island_top: false,
            toolbar_top: vec![],
            toolbar_bottom: vec![],
            hidden_parts: vec![],
            arrange: serde_json::json!({}),
            tab_width: 220.0,
            tab_height: 0.0,
            tab_shape: "rounded".into(),
            tab_animations: true,
            preview_delay: 400.0,
            preview_picture: true,
            close_button: String::new(),
            pin_style: "tiles".into(),
            active_style: "card".into(),
            icon_tabs: false,
            new_tab_button: "default".into(),
            group_style: "dot".into(),
            search_engine: "google".into(),
            custom_search: String::new(),
            region: "auto".into(),
            https_first: true,
            adblock: true,
            dark_pages: false,
            save_passwords: true,
            fill_passwords: true,
            ask_owner: true,
            offer_cards: true,
            tab_previews: true,
            battery_saver: true,
            sync_folder: String::new(),
            sync_history: false,
            island_autohide: true,
            switch_to_link_tabs: false,
            group_link_tabs: true,
            restore_session: true,
            page_zoom: 100.0,
            clear_history_on_exit: false,
            sleep_pace: "normal".into(),
            close_old_tabs: "never".into(),
            new_tab_position: "next".into(),
            show_shortcuts: true,
            show_claude_button: true,
            ai_open: "window".into(),
            ai_toggle: false,
            ai_on_top: false,
            ai_resume: true,
            ai_dock_width: 420.0,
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
            asked_chatgpt_plugin: false,
            discord_presence: false,
            discord_sites: true,
            discord_titles: false,
            auto_update: true,
            ask_where_to_save: false,
            ext_dev: false,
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

    /// "light", "dark" or "system" (follow Windows) right now: "time" is
    /// turned into light or dark by the clock.
    pub fn effective_theme(&self) -> &str {
        match self.theme.as_str() {
            "time" if dark_at(local_minutes(), &self.dark_from, &self.light_from) => "dark",
            "time" => "light",
            t => t,
        }
    }

    /// Height of the bar across the top, and of Slim bar's strip.
    pub fn top_bar(&self) -> f64 {
        self.bar_height
    }
    pub fn slim_bar(&self) -> f64 {
        self.bar_height - 10.0
    }

    /// Numbers from a file or a sync stay within what the interface can draw.
    fn tidy(&mut self) {
        self.column_width = self.column_width.clamp(180.0, 420.0);
        self.page_zoom = self.page_zoom.clamp(50.0, 200.0);
        self.gradient_angle = self.gradient_angle.clamp(0.0, 360.0);
        self.tint = self.tint.clamp(0.0, 400.0);
        self.see_through = self.see_through.clamp(0.0, 100.0);
        self.blur = self.blur.clamp(0.0, 30.0);
        self.liquid_bend = self.liquid_bend.clamp(0.0, 100.0);
        self.corner_radius = self.corner_radius.clamp(0.0, 18.0);
        self.font_size = self.font_size.clamp(11.0, 17.0);
        self.glow = self.glow.clamp(0.0, 100.0);
        self.bar_height = self.bar_height.clamp(40.0, 64.0);
        self.ai_dock_width = self.ai_dock_width.clamp(320.0, 720.0);
        self.tab_width = self.tab_width.clamp(100.0, 320.0);
        if self.tab_height != 0.0 {
            self.tab_height = self.tab_height.clamp(24.0, 48.0);
        }
        self.preview_delay = self.preview_delay.clamp(100.0, 1500.0);
        // Every layout filled in is about 5 KB: anything far beyond isn't ours.
        if !self.arrange.is_object() || self.arrange.to_string().len() > 40_000 {
            self.arrange = serde_json::json!({});
        }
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

    /// How many tabs behind stay loaded, and after how many seconds the ones
    /// you used longest ago sleep when there are more. None: only pace() counts.
    pub fn keep_loaded(&self) -> Option<(usize, u64)> {
        match self.sleep_pace.as_str() {
            "never" | "later" => None,
            "sooner" => Some((1, 2 * 60)),
            _ => Some((3, 5 * 60)),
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

/// "19:30" as minutes after midnight.
fn minutes(time: &str) -> Option<u32> {
    let (h, m) = time.split_once(':')?;
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// Is `now` in the dark part of the day? The dark part may cross midnight.
fn dark_at(now: u32, dark_from: &str, light_from: &str) -> bool {
    let (dark, light) = (minutes(dark_from).unwrap_or(19 * 60), minutes(light_from).unwrap_or(7 * 60));
    if dark <= light {
        now >= dark && now < light
    } else {
        now >= dark || now < light
    }
}

fn local_minutes() -> u32 {
    #[cfg(windows)]
    {
        let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        u32::from(t.wHour) * 60 + u32::from(t.wMinute)
    }
    #[cfg(not(windows))]
    {
        // SAFETY: both structures are plain numbers and only used here.
        unsafe {
            let now = libc::time(std::ptr::null_mut());
            let mut t: libc::tm = std::mem::zeroed();
            if libc::localtime_r(&now, &mut t).is_null() {
                return 12 * 60;
            }
            t.tm_hour as u32 * 60 + t.tm_min as u32
        }
    }
}

static SETTINGS: OnceLock<Mutex<Settings>> = OnceLock::new();
const FILE: &str = "settings.json";

fn cell() -> &'static Mutex<Settings> {
    SETTINGS.get_or_init(|| {
        let mut s: Settings = crate::store::load(FILE);
        s.tidy();
        Mutex::new(s)
    })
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
    s.tidy();
    crate::store::save(FILE, &*s);
    s.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_arrangement_is_kept_and_junk_is_not() {
        let mine = serde_json::json!({ "side": { "col": [{ "i": ["tabs"], "a": "" }] } });
        let mut s: Settings = serde_json::from_value(serde_json::json!({ "arrange": mine.clone() })).unwrap();
        s.tidy();
        assert_eq!(s.arrange, mine);
        for junk in [serde_json::json!(5), serde_json::json!(["x"]), serde_json::json!({ "side": "x".repeat(50_000) })] {
            s.arrange = junk;
            s.tidy();
            assert_eq!(s.arrange, serde_json::json!({}));
        }
        let old: Settings = serde_json::from_str("{}").unwrap();
        assert!(old.arrange.is_object());
    }
}
