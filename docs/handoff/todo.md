# To do

## Now (owner's list from 2026-11-29)
- [ ] Passwords page: list, search, show/copy, edit, delete; key button on sign-in pages;
      Seek's own save prompt after login (one vault; maybe turn WebView2 autosave off)
- [ ] Credit cards: save (never CVV), DPAPI-encrypted, fill at checkout, manage in Settings
- [ ] New-tab shortcut tiles like Chrome (add/edit/remove, most-visited), import Chrome custom_links
- [ ] "Make Seek my default browser": HKCU registration + open ms-settings:defaultapps
- [ ] Claude button + Ctrl+J: claude.ai beside the page (split view)
- [ ] More settings
- [ ] Claude plugin: local control endpoint in Seek (off by default, token, localhost) +
      stdio MCP server registered in the Claude desktop app (list/open/select/close tabs,
      read page, screenshot, click/type)

## Known issues
- GPU process memory grows (400→510 MB in 4 min with 5 tabs): investigate.
- Confirm background tabs actually suspend/sleep on the real PC and measure the saving.
- Spaces share cookies.
- Multi-webview is Tauri-unstable: watch Tauri updates.

## Later
- Installer (`cargo tauri build`, NSIS) and auto-update.
- Extensions? (WebView2 supports some via AddBrowserExtension.)
