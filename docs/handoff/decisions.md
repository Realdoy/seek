# Decisions

- **Tauri 2 (Rust) + WebView2**, chosen by the owner over Electron/CEF/native. WebView2 is
  already on Windows, so seek.exe is ~7 MB. Uses Tauri's `unstable` multi-webview
  (one UI webview + one child webview per tab).
- **Tab lifecycle** to save RAM: hidden (memory target low) → suspended (TrySuspend) →
  asleep (webview closed, reloads on click). Pace in Settings (sooner/normal/later/never;
  normal = 5 min / 30 min). Audible, pinned and "keep awake" tabs are spared.
- **Ad blocking** with adblock-rust + EasyList/EasyPrivacy, fetched weekly over native-tls
  (rustls default crashed on start on Windows; fixed in 7a22b99).
- **Data** is JSON in `%APPDATA%\app.seek.browser` (settings, history.jsonl, bookmarks,
  sites, session). Passwords in `passwords.bin`, encrypted with Windows DPAPI.
- **Passwords import** via the browser's CSV export: Chrome's own store uses app-bound
  encryption, so reading it directly isn't possible. Pages only get logins for the host
  actually in the tab, over https.
- **One password vault**: WebView2's own password autosave is turned off; Seek asks
  "Save password?" itself (card in the column) and keeps everything in `passwords.bin`,
  so the Passwords page shows all of it. Sites can be put on a "never" list.
- **Page ↔ Seek messages are JSON strings**: Tauri's script in every page passes only
  strings through `chrome.webview.postMessage`. Rust parses either form.
- **fill.js goes in via `WebviewBuilder::initialization_script`**, so it runs on a tab's
  very first page (the old `AddScriptToExecuteOnDocumentCreated` in `prepare()` came too late).
- **Password matching** (2026-12-13): a page (or frame) is only ever given logins for its own host, its
  parent or child; other hosts of the same site (public suffix list) only appear in Seek's key button
  menu, filled when you pick one. In a frame from another site nothing is filled by itself.
- **Cards** in `cards.bin` (DPAPI), never the CVV. A page can only say "I have card
  fields"; the card goes in only when the owner picks it from the card button in Seek's
  interface, so a page can't pull card numbers by itself.
- **Default browser**: registered under HKCU only (no admin), then Windows' Default apps
  is opened on Seek; Windows requires the owner to click "Set default" themselves.
  Anything started from the Claude app's terminal runs inside the Claude Store app's
  container, whose HKCU writes go to a private hive Windows ignores (files in %APPDATA%
  were not redirected). So registration runs via WMI (`Win32_Process.Create`) in
  install.ps1, and Seek is installed to %LOCALAPPDATA%\Programs\Seek so the registered
  path doesn't change with rebuilds.
- **Settings window**: Settings/History/Bookmarks moved out of the overlay into a real
  window (owner's ask). It loads the same index.html with `?window=settings`; app.js
  hides the column and turns `Seek.openPanel` into "open/focus that window" in the main
  window. Rust emits `tabs` and `settings` to both labels.
- **Claude (Ctrl+J) has a window type of its own** (2026-12-22, replaces the split view and the friend's aiWindow,
  which was a normal Seek window): assistant.rs. A normal Windows frame with one webview, no interface webview, not in
  browser.rs' windows or tabs. Agents can't see it. One webview, label `tab-0` (no real tab gets 0), so
  passwords, ad blocking, zoom and downloads work as in a tab; own window, small window and side panel only reparent it,
  so nothing reloads. Same WebView2 profile as the space you press it from (separate logins get their own chat).
  X closes it for real (memory comes back; the chat's address is kept in assistant-window.json); hidden with the
  shortcut it closes after the tab sleep time. Links leave for a Seek tab unless they're part of signing in (`stays`).
  Extra choices sit in the title bar's right-click menu (Windows' system menu), so no toolbar was added. In its own
  window only Ctrl+J, Ctrl+W, Ctrl+T, Ctrl+N, Ctrl+Shift+J and Ctrl+, are Seek's; Ctrl+K stays Claude's search.
  Normal downloads show WebView2's own box there (no column for Seek's card). Camera/mic questions show a Windows
  dialog with the same choices as the card, answered through permissions.rs, so Settings › Permissions has them.
- **Claude control** = local HTTP endpoint inside Seek + a separate stdio MCP binary
  (`seek-mcp`), rather than an MCP server inside seek.exe: Claude starts its own process,
  Seek stays the only thing touching webviews. Page access goes through WebView2's
  `CallDevToolsProtocolMethod` (Runtime.evaluate, Page.captureScreenshot), run off the main thread.
- **Plugin suggestion** (owner: "ask them to download the Seek X Claude plugin, they don't have to"): a
  dismissible card in the column (same system as the password/default-browser cards), never a popup over
  Claude. Shown once per run when a claude.ai tab is on screen, until set up or "Don't ask again".
- **Updates**: GitHub Releases + tauri-plugin-updater, signed with a minisign key kept in
  %USERPROFILE%\.seek-keys on the owner's PC (never in the repo). latest.json is a release
  asset at releases/latest/download/latest.json. Installer is NSIS per-user
  (%LOCALAPPDATA%\Seek); install.ps1 uses the same installer so dev installs = real installs.
- **Downloads** go through WebView2's DownloadStarting with Handled=true for every file (no WebView2 bubble;
  programs get Windows' "Keep this file?" through SaveFileSecurityCheckStarting, answered by Keep/Delete in
  Seek's list); Seek's card + own window show them;
  the list lives in Rust (downloads.rs), COM download objects stay on the main thread.
- **Permissions** are asked by Seek (card in the column), not WebView2's dialog. permissions.rs decides and keeps the
  answers (permissions.json); WebView2 is told not to save them (SavesInProfile false), except saved notification
  answers, which are copied into its profile. Deferral + args are held on the main thread until answered.
- **AI app permissions** go by the name the app gives itself (MCP clientInfo) behind control.json's token. They keep an
  honest app to what you chose; they can't stop another program on the PC from using a trusted app's name.
  The agent's own app (Claude) still has its own prompts: its supported fix is "Always allow" per tool in Claude ›
  Settings › Connectors › Seek. Tool labels stay honest (click/type = can change things), even though Claude's Auto
  mode checks those more: don't relabel them to skip that check.
- **Extensions** use WebView2's profile API (AddBrowserExtension etc.), which needs
  `browser_extensions_enabled(true)` on *every* webview sharing the environment (ui, tabs,
  settings window, popups) or creation fails. Extensions persist in the WebView2 profile;
  their unpacked files live in %APPDATA%\app.seek.browser\extensions\<store id>.
- **Tab switching on mousedown**: the column redraws on every title/icon/loading change, and a row
  replaced between mousedown and mouseup loses the click; selecting on mousedown fixes "needs two clicks".
- **Popups**: window.open with a size, or a sign-in host (accounts.google.com, login.microsoftonline.com,
  appleid.apple.com...), becomes a real popup window via on_new_window → NewWindowResponse::Create
  (keeps window.opener; closes on WindowCloseRequested). Other new-window links become tabs.
- **Downloads of programs/scripts** keep WebView2's own download box (Handled=false): Windows' "keep
  this file?" check only shows there; hidden, such downloads never finished.
- **Music**: one thing plays at a time: a tab starting audio pauses other tabs (seekMedia pause via
  media.js) and Windows media sessions of other apps (GlobalSystemMediaTransportControlsSessionManager,
  TryPauseAsync), resumed 3 s after Seek goes quiet. Music tab = pinned + keep_awake.
- **Onboarding** (2026-12-20 redo: import second, every found browser is a choice, no forced re-show; 2026-12-21: AI step lists whatever agents.rs knows, so new agents need no tour change; logos from Simple Icons in ui/brands, owner asked for icons instead of letters): welcome.js, shown when settings.onboardingDone < 1.0 (so existing users see it once
  after updating to 1.0); existing choices are pre-selected.
- **Tab switching happens on mouse-up on the same tab id** (1.0's mousedown redraw cancelled drags);
  redraws are held while a drag is in progress (Seek.dragging / pendingDraw).
- **Tab in its own window**: `Webview::reparent` into a plain native window + `set_auto_resize`,
  `Tab.window` = label; select() focuses that window; lifecycle never freezes it; closing the window
  (prevent_close) reparents back first. Not a full second Seek window yet.
- **Glass**: the window's theme is set to Seek's theme so Windows tints Mica/Acrylic correctly;
  default style Acrylic ("Frosted"), Mica as "Subtle".
- **Glass stays clear**: readability comes from its tone, dimming and a halo round the text, not from more white. That's the original's rule too.
- **Liquid Glass** (Joschy186, ui/liquid-glass/): glass can only bend what is in the same document. That works because a
  page under a menu is a still picture there (#cover-pic); it can't work over a live page, nor on the Island dock (its own
  webview). The glass is a separate pane behind the content, so his styles never meet Seek's. Its size follows late and only
  past 25 %, as each new size costs up to 0.1 s. `opacity` on a surface or its parents
  blinds the glass: it opens plain first, and closes by fading its parts.
- **Music apps in Now playing**: GlobalSystemMediaTransportControlsSessionManager read every 3 s on a
  background thread (event only when it changes); controls via TryTogglePlayPause/Skip.
- **Startup**: window at ~60 ms, interface ready ~0.4 s (SEEK_TIMING=1 prints steps). The benchmark's
  start-up number is coarse (process lookups take a few hundred ms).
- **Spaces share cookies** (Tauri doesn't expose per-space WebView2 profiles). Private
  tabs use incognito.
- Repo: github.com/Realdoy/seek, push straight to `main`, commits authored as Realdoy.
- **App icon / logo** (rebrand 2026-12-21): the owner's new brand kit, a paper-plane arrow, a custom "Seek"
  wordmark, tagline "Browse your way." with a mint dot (#1fe0a0 on light; art uses ~#23f9b0). Source SVGs
  (arrow, wordmark, horizontal and stacked lockups, black and white) and the brand picture are in
  `assets/logo/brand/`. The app icon stays a white arrow on a near-black rounded tile.
  **All icons come from `node tools/make_icons.js`** (Playwright/Chromium render): assets/logo/seek-icon-1024.png
  + .svg, src-tauri/icons (png + ico with PNG frames 16-256; small sizes get a fuller tile and bigger arrow),
  ui/logo.png, site/logo.png, site/favicon.png. In-app the arrow is `SEEK_ARROW` in ui/icons.js (same shape
  in a 24 box; downloads marks, eggs and fly-away animation use it). Site art arrows come from
  tools/make_art.py's ARROW. Previous logo: assets/logo/seek-logo-original.png (2026-11-30).
  Changing only icon files doesn't make cargo rebuild seek.exe: touch build.rs, then run install.ps1.
- **Website**: static site in `site/`, GitHub Pages via Actions (repo is public, so free). No framework,
  no build step. Benchmarks only ever come from bench/results.json (schema: measured, machine, notes,
  browsers[{name, version, installer_mb, disk_mb, ram_idle_mb, ram_5tabs_mb, startup_ms, ...}];
  any other `*_mb`/`*_ms`/`*_pct` field gets its own chart automatically).
- **Seek windows (1.2)**: one `Browser` with every tab; `Tab.window` = the window label (None = "main",
  others "win-N" with interface webview "ui-win-N"). The window in use is "current": its active tab, space,
  covered and peek live in `Browser` itself, the others in `others: Vec<WinState>`; `focus()` swaps. Made
  current by: window focus, any interface command from that window (invoke handler wrapper in main.rs, except
  passive ones like peek/snapshot), a key pressed in a page. `changed()` sends each window's interface only its
  own tabs. Interfaces listen with `getCurrentWebview().listen` (global `listen` also receives events
  emitted to other webviews). Spaces are shared by all windows.
- **Tauri drag-drop handler off** on interface webviews: on Windows it breaks HTML drag and drop.
- **SmartScreen on**: every webview gets `additional_browser_args("--disable-features=msWebOOUI,msPdfOOUI")`
  (extensions::BROWSER_ARGS); wry's default also disabled msSmartScreenProtection.
- **Sleep pace 1.2**: Normal = freeze 1 min, sleep 15 min (was 2/30); Sooner 30 s/5 min. 85 %+ memory in use:
  freeze at 15 s, sleep at 5 min.
- **Few tabs stay loaded** (after 2.0.0): time alone kept every tab of the last 15 min in memory, so beyond the last 3 the
  oldest sleep after 5 min. Freezing was not enough (~6 %). Typed text, calls, downloads and private tabs are left alone.
- **Payment frames**: fill_card also runs cardframe.js in each first-level frame (FrameCreated, ExecuteScript);
  the script itself checks its frame's own hostname against PAYMENT_HOSTS and that it's https.
- **UI 1.3**: refinements live in the last block of ui/theme.css ("1.3: refinement pass"); motion is transform/opacity only, on open/hover, never on redraw (rows are rebuilt on every state change, so no row enter animations). prefers-reduced-motion turns all of it off.
- **Island (1.4)**: dock and corner buttons are separate webviews (dock.html, labels ui-dock-<win>, ui-ctl-<win>) added to the window, shaped with SetWindowRgn (round rect) on the wry container HWND and raised with SetWindowPos(HWND_TOP) after every page show (island::sync). They get "tabs"/"settings" like the interface. Auto-hide: a 250 ms GetCursorPos check (only in Island). Page area = whole window (minus page inset).
- **Full screen (1.4)**: ContainsFullScreenElementChanged -> window.set_fullscreen + Browser.fullscreen -> page_area_of gives that window's page everything.
- **Separate logins per space**: Space.separate -> WebviewBuilder.profile_identifier("seek-space-" + id) (same browser process); popups from such a tab use the same profile; switching restarts the space's open pages; private tabs stay incognito. Extensions are per profile (not in separate spaces).
- **Sync**: tools are sync.rs; three-way merge for bookmarks/reading list (sync-state.json remembers the last common set, so deletions travel); settings/shortcuts last-writer-wins with change times; a joining PC takes the shared ones. Secrets: PBKDF2-SHA256 210k + AES-256-GCM (aes-gcm, pbkdf2, sha2 crates); passphrase stored per PC with DPAPI.
- **Memory per tab**: ICoreWebView2_20 FrameId per tab (prepare) + Environment13.GetProcessExtendedInfos -> renderer pid -> private bytes. Keep the frame-info collection alive while iterating (dropping it first crashed).
- **Per-site zoom**: ZoomFactorChanged (only fires for the person's own zoom) stores sites.json zoom; navigation applies zoom_for(url); the tab's zoom is noted for the field badge.
- **Settings search (1.4.1)**: panels.js renders every section once into detached boxes to index its .opt rows (title, help); KEYWORDS find sections, ROW_KEYS add words to single rows. Keep new settings as opt(title, help, control) so they are found.
- **Link tabs (1.4.1)**: on_new_window (no size, not sign-in) -> browser::open_from_link: after the opener and its earlier link tabs (Tab.opener), same group, background unless settings.switch_to_link_tabs. Since the link-groups update: no group yet -> a new one (Browser::add_link_tab, Group.auto), off with groupLinkTabs.
- **Popup first page** (WebView2): no init scripts and no chrome.webview messages on the page window.open
  loads. Seek injects fill.js with ExecuteScript and polls its outbox (popups only, 200 ms, they are
  short-lived); a sent sign-in form is read from the popup's own document request, never from a copy taken
  while typing (it could miss the last letter and save a wrong password).
- **Address follows in-page moves (1.4.3)**: on_page_load misses history.pushState / #fragment moves (YouTube,
  TikTok switching videos), so the tab kept the first page's address (bar, Copy link, bookmarks, session).
  webview2::prepare adds SourceChanged -> browser::page_moved: sets Tab.url, and when IsNewDocument is false
  also records a history visit (the title arrives later through on_document_title_changed -> retitle).
- **Agents' own spaces (1.5)**: owner shared lite.ego.app ("like that but better", all of the plan, and not only
  for Claude: Codex etc. too). Plan doc: https://claude.ai/artifact/XR2LVdWg1rFf5xuNrqkSvZ. seek-mcp passes the
  MCP clientInfo.name as "agent"; control::agent_name maps it ("Claude", "Codex", "Cursor"...). open_url puts the
  tab in that agent's space (Space.agent = name, made on first use, shares logins) unless settings.agents_own_space
  is off or the agent passes show:true. browser::run_behind wakes/makes a tab's webview placed just PAST THE
  WINDOW'S RIGHT EDGE: Windows clips it, but it still draws, so Page.captureScreenshot works (tested). Calls with
  no tabId go to the tab the agent used last. Card in the column ("agent" event): Watch / Take over / Stop; Stop
  (control STOPPED) refuses every call but list_tabs until "Let it continue" or a restart. The session never
  saves an agent space as the one in front.
- **Deep reading (1.5)**: READ_JS walks shadow roots and same-origin iframes; other sites' frames are read via
  webview2::eval_frames (FRAMES list, ExecuteScript) with refs "f<frame>-<n>"; refs live in window.__seekRefs
  (no DOM attributes). Element list is capped by maxChars/40. Typing into a hidden field errors with a hint.
  run_steps runs several tools in one call; wait polls for text.
- **Connecting agents (1.5)**: agents.rs writes Seek's own "seek" entry only: Claude Code ~/.claude.json
  mcpServers (type stdio), Codex ~/.codex/config.toml [mcp_servers.seek] (plain text edit, literal string path),
  Cursor ~/.cursor/mcp.json; .before-seek.bak backups. A SEEK_DATA_DIR test copy refuses to touch the Claude app.
- **Region (2026-12-19)**: searches carry the country/language (Google hl/gl etc.) and WebView2 gets --accept-lang,
  from Settings > Browsing > Region, default "Same as Windows" (home location wins for the country, so an English
  Windows in Luxembourg still gets LU). Nothing is sent anywhere new; it only changes what the search URL says.
- **Allow prompts belong to the agent's app** (2026-12-21): Seek can't switch them off from its side. It marks tools
  read-only/destructive (MCP annotations) and, where the app has a file setting, writes it on Connect
  (Claude Code allow rule, Codex approval mode, Gemini trust), behind "Agents don't ask before each step" (on by
  default, the owner asked for it). The safety net moves into Seek: ask_user cards before buy/send/post/delete,
  plus Stop. Not done: anything that edits the Claude desktop app's own permission store (undocumented).
- **Ask from Ctrl+K runs the person's own agent CLI** (Claude Code / Codex / Gemini CLI, their own sign-in and plan)
  with Seek's MCP, instead of Seek calling an AI API itself: no API keys in Seek, nothing extra in seek.exe (RAM),
  and the same tools and card as any agent. Chat sites only get the question (they can't act in Seek).
- **Routines replay recorded steps without an AI** (fast, free, works offline from the AI); when a step no longer
  fits the page, the AI takes over from there rather than Seek guessing.

- **Spotify key (2026-12-21)**: Seek ships no Spotify key (Spotify caps hobby apps at 5 Premium users; public
  keys only for companies with 250k MAU). Everyone gets Windows media sessions; Connect Spotify is optional with
  each person's own Client ID. Real crossfade = Spotify's own setting; Seek only fades on skip.
- **Shortcuts live in keys.rs, one table for pages and the interface** (2026-12-21): the keys are kept as text
  in keys.json (only what you changed), turned once into a HashMap of numbers. Pages look keys up in Rust;
  the interface gets the same table, so a change works everywhere at once with no restart.
- **A profile is a separate process** (2026-12-21), not a WebView2 profile inside one Seek: every store in Rust is one global per
  process, so this isolates passwords, history and settings completely with little code, and a closed profile costs nothing.
  Cost: two open profiles = two WebView2 browser processes. For only a second login, a space with "Separate logins" is lighter.
  Single-instance is per profile because main.rs changes the identifier in the Tauri context before it starts.
- **Profiles in one window are two windows taking turns** (2026-12-23, swap.rs): real sharing would mean every global store per
  profile in one process. Instead the new window opens exactly over the old, which hides once the new one has drawn. They talk
  through small files in the profile folders (works the same on every system, survives a crash). The left profile closes
  after 5 minutes because memory comes first.
- **Now playing order** (2026-12-21): the tab you're on, then streaming sites (a host list in extras.js, or any page
  that names its song/video), then music apps, then other tabs. A tab counts only once it was really heard, so a
  silent looping video never takes over the card. The Island dock's small button is unchanged.
- **A new tab is a real tab showing the Start page** (2026-12-21, owner's choice): address `seek://start`, no webview
  (so next to no memory), drawn by the interface. Opening something turns that tab into the page. New tab again goes
  back to the empty one in that space and window. Not saved in the session, not offered to agents or suggestions.
  The search box opens only once you type (owner's choice). Private tabs still open the search box straight away.
- **Style named elements, not bare `span`, in rows that hold controls** (2026-12-21): the avatar is made of spans, and a
  `.space-title span` rule meant for the name broke it. Menus belonging to a button pass its rectangle to `openMenu`.
- **Customisation** (2026-12-22): every look setting is a field in settings.json with today's value as default;
  ui/look.js is the only place that turns them into CSS (column, bars, Settings window, Island dock), and
  custom.css only acts when a setting changes. Toolbar buttons are moved in the page, not duplicated, so their
  click handlers go with them (empty lists = Seek's arrangement; Settings can't be hidden). Sizes and corners in
  theme.css go through --fs and --rs: write new ones as calc(Npx * var(--fs, 1)). Gradient goes on body, not into
  --frame-bg (other rules mix that colour). No new libraries, webviews or fonts.
- **Profile looks across processes** (2026-12-21): theme, accent and wallpaper live in each profile's own
  settings, which a running profile would overwrite. Editing another profile leaves `look-next.json` (only those
  keys) in its folder; it applies it at start or when its window next gets focus. Spaces still wearing the old
  accent follow it; hand-coloured ones don't. Photos are small data URLs in the shared `avatars/<id>.txt`.
- **Duplicate copies files by name** (settings minus sync/agent/upload/AI-chat choices, keys, wallpaper, photo),
  never a folder, so cookies, history and passwords can't come along.
- **Profile reordering uses pointer events**: HTML drag and drop depends on Tauri's drop catcher being off.
- **Dismissal** (2026-12-22): ui/dismiss.js holds a stack of layers and the only click-outside, Esc and blur
  listeners. New temporary UI: `SeekLayers.open({id, node, dismiss})`, close it through `SeekLayers.end`; don't add
  document listeners. A form that can lose typing gets class "guarded" and `_unsaved()`. #overlay is
  click-through; its `.catch` child, sized to the page area, takes presses meant for the page, so Seek's own chrome
  stays usable. The page is shown again only after the 120 ms fade (a native page would pop over it). `cover`
  has a `focus` flag (keyboard focus back to a Seek button), and covering an already covered page keeps the old
  picture instead of photographing a hidden one. The welcome tour is deliberately not a layer (Esc/Skip only).
- **Who may call Seek's commands** (2026-12-22): without an app manifest Tauri lets every webview on `tauri.localhost` call
  every command, whatever the capabilities say. `own_webview()` in main.rs checks the label (ui, ui-*, settings), and
  every page webview needs `.on_navigation(|u| !omnibox::is_internal(u))`. New webviews for pages: add that line.
- **Passwords go to the exact host only** (2026-12-22): blogs and customer pages share a parent domain with sign-in pages.
  Related hosts are offered from the key button. A frame from another site gets none (iCloud's Apple sign-in included).
- **Card frames are decided in Rust** from the frame's real address (webview2.rs `Framed`): a check in the page's own
  world can be faked by the page.
- **locker.rs for anything encrypted that syncs** (vault.rs does the encrypting, per system): entries carry a time and deleted ones leave a mark, so newest wins. A file
  that exists but can't be read is never saved over.
- **The sync file's settings are not secret or signed**, so search engine, custom search, HTTPS first and ad blocking stay
  per PC: someone who can write to the shared folder could redirect searches.
- **Agents open http and https only**, and Gemini runs without --yolo (it may use Seek's tools, nothing else).
- **Linux and Mac use the system's WebKit** (2026-12-22), not a bundled Chromium: same idea as WebView2 on Windows (small,
  low RAM). The price is no Chrome extensions there. Engine code stays behind `webview2.rs`'s `imp`, so Windows is unchanged.
- **Welcome tour: Next does what's ticked** (owner, 2026-12-22): import, AI apps and default browser have no button of their
  own. A step sets `f.next` (async; returns a note for the next step, or false to stay). A failure stays once, then Next
  goes on. Every ticked thing says so ("Press Next to bring over Chrome."). tools/ui-tests/welcome.js guards it.
- **Engine stays WebView2; Edge's look is replaced piece by piece** (2026-12-22, engine change is the owner's decision). Checked: CEF
  (Chromium inside Seek) is a 132 MB download and 412 MB unpacked (measured, CEF 150 minimal, 51 MB of it languages); Tauri only has it in
  the 3.0 alpha, without Chromium's sandbox on Windows; its ready-made builds lack H.264/AAC (own Chromium builds needed); every
  security update would have to be shipped by us; everything in webview2.rs would be rewritten. It wouldn't lower RAM.
- **Page menu is drawn in the page, not in a webview of its own**: no extra process or RAM. It runs in an isolated world with a closed
  shadow root, and any change to its element closes it, because "Paste" picked by a page would hand it the clipboard.

- **Holiday looks are a layer, not a theme** (2026-12-23): worked out from the date each time the look is applied, never saved into your
  own look settings. New ones go in holiday.js (dates, accent, line under the clock), holiday.css and festive.js.
- **VirusTotal** (2026-12-22): its website in a tab, no API key: a key in Seek would be public and shared by everyone (its free
  limit is per key), and an own key means an account. Files are never uploaded; only the fingerprint goes out.
- **Skins are data, not CSS** (2026-12-23): Opera GX mods carry CSS and scripts; Seek's hold only named settings with fixed choices, so a
  stranger's skin can't run, load or imitate anything, and one file of rules serves the app and GitHub. Hosted in the main
  repository (free, no server); people upload with an issue form, and the owner's label is the only way in.
- **WebKit: never use the view's address to decide who is asking** (`view.uri()` / `WKWebView.URL`): it is the next site's while the old page still runs. Ask Seek's script in the page.
- **Edit mode snaps, except on the new tab screen** (2026-12-23): sidebar and bar are lines of parts, so nothing can overlap the tabs or leave the
  window at another size. One setting, `arrange`; empty = Seek's own (toolbar.js), which a layout never touched keeps. Rust only checks it's an
  object under 40 KB; arrange.js trusts nothing in it (`SeekArrange.cleanAll`), so skins may carry it. A new part of the interface goes into
  `PARTS` there; it then finds a place in old arrangements by itself. hiddenParts stays the one list for parts Settings can hide too.
- **Claims stay checkable** (2026-12-23): no "no ads", "nothing is sent" or statements about other browsers we can't prove; numbers name the Seek
  version they were measured with. Other companies' names and logos only to name them, with the "not connected" line.
- **Unbreak lists: exceptions only** (2026-12-23): uBlock's list is GPL 3 and Brave's MPL 2. Seek fetches them on the user's computer like
  EasyList and ships neither. Their own blocking rules need replacement scripts Seek doesn't have, so only `@@`, `#@#` and `badfilter` lines go in.
- **Nothing in a page is replaced to watch it** (no wrapped getUserMedia or RTCPeerConnection): bot checks look for that and lock you out. Calls
  are found over DevTools (`in_call`) when a tab is about to freeze.
- **The zoom you set is also WebView2's default for the tab**: otherwise it drops it at the next page. So Ctrl+0 is Seek's own (findkey.js "zoom0").
- **Not built on purpose** (the friend's list agrees): push messages while a page is closed, the Web Payment API. WebView2 can't do either.
- **The interface has a WebView2 profile of its own** (2026-12-23, for 2.2): extensions belong to a profile, so this keeps them away from Seek's
  windows and passwords. 1 to 4 MB more, measured on GitHub's Windows machines; same browser process.
- **Seek's own full screen on old Linux systems** (2026-12-23): Ubuntu 22.04's WebKit crashes in its own; waiting for Ubuntu to rebuild it isn't in our hands.
- **Linux updates ask for the password** (pkexec, 2026-12-23): packages belong to the system. An AppImage that replaces itself wouldn't ask, but is much bigger.
- **Closing a tab always goes back to where it was opened** (owner, 2026-12-24), also with more links of that page still open (Chrome would show the next of those).
- Closing a pinned tab keeps its icon and goes back to the page that was pinned (2026-12-24, owner expects a shortcut).
- **Links from a pin get a group of their own** (owner, 2026-12-24; before, pins made none): the pin stays outside, so one tab is enough to keep it.
- **Videos in a tab opened behind wait by pausing them** (hold.js, 2026-12-24), not by replacing `play()`: bot checks look for replaced functions.
- **What's new comes from one file per version, built in** (2026-12-24), not fetched from GitHub: no request at start, it works offline, and a missing text stops the release.
- **A taskbar pin is a way in, not an app window** (2026-12-28): it opens the site as a tab in Seek. A window per site would cost RAM and wasn't asked for.
- **Seek's extension store takes no code from strangers** (2026-12-29): an extension can read every page and Seek holds passwords, and the owner can't check
  code. So a suggestion can only name an extension from the Chrome Web Store (checked and signed by Google); Seek-made ones come in as a change to the
  repository that was read. Free: it's a folder on GitHub, no server. Whoever can push to main can change the Seek-made ones for everyone who has them.
