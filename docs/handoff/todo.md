# To do

## Now
- [ ] Claude plugin: local control endpoint in Seek (off by default, token, localhost) +
      stdio MCP server registered in the Claude desktop app (list/open/select/close tabs,
      read page, screenshot, click/type)

## Done 2026-11-29 (owner's list)
- [x] Passwords page, key button, Seek's own save prompt (WebView2 autosave turned off)
- [x] Credit cards (never CVV, DPAPI, card button, Settings page)
- [x] New-tab shortcut tiles + Chrome `custom_links` import
- [x] Default browser: HKCU registration + ms-settings:defaultapps?registeredAppUser=Seek,
      button in Settings › Browsing, one-time card in the column
- [x] Claude button + Ctrl+J (split view)
- [x] More settings: page zoom, clear history on exit, fill/save passwords toggles,
      offer cards, show shortcuts, Claude button / beside / address

## Known issues
- GPU process memory grows (400→510 MB in 4 min with 5 tabs): investigate.
- Confirm background tabs actually suspend/sleep on the real PC and measure the saving.
- Card fields inside payment iframes (Stripe etc.) aren't seen: fill.js runs in the top frame only.
- doc.js (site CSS, dark pages) is still registered after a tab's first navigation starts,
  so it misses a tab's first page; fill.js was moved to `initialization_script` for this.
- Tauri injects `__TAURI_INTERNALS__` into web pages too; capabilities limit commands to the
  `ui` webview, but keep it in mind.
- Spaces share cookies.
- Multi-webview is Tauri-unstable: watch Tauri updates.

## Later
- Installer (`cargo tauri build`, NSIS) and auto-update. Default-browser registration
  points at `target\release\seek.exe`; an installer should re-register its own path.
- Extensions? (WebView2 supports some via AddBrowserExtension.)
