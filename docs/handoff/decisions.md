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
- **Spaces share cookies** (Tauri doesn't expose per-space WebView2 profiles). Private
  tabs use incognito.
- Repo: github.com/Realdoy/seek, push straight to `main`, commits authored as Realdoy.
