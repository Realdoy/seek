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
- **Cards** in `cards.bin` (DPAPI), never the CVV. A page can only say "I have card
  fields"; the card goes in only when the owner picks it from the card button in Seek's
  interface, so a page can't pull card numbers by itself.
- **Default browser**: registered under HKCU only (no admin), then Windows' Default apps
  is opened on Seek; Windows requires the owner to click "Set default" themselves.
- **Claude**: Ctrl+J / button opens `claudeUrl` (default claude.ai/new) in split view
  beside the current tab; pressing again closes the split. Ctrl+J was free (no downloads page).
- **Claude control** = local HTTP endpoint inside Seek + a separate stdio MCP binary
  (`seek-mcp`), rather than an MCP server inside seek.exe: Claude starts its own process,
  Seek stays the only thing touching webviews. Page access goes through WebView2's
  `CallDevToolsProtocolMethod` (Runtime.evaluate, Page.captureScreenshot), run off the main thread.
- **Spaces share cookies** (Tauri doesn't expose per-space WebView2 profiles). Private
  tabs use incognito.
- Repo: github.com/Realdoy/seek, push straight to `main`, commits authored as Realdoy.
