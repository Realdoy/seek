# To do

## Now
- [ ] Owner to confirm the Claude plugin works in the Claude desktop app after a full restart.
      The Store build of Claude reads %LOCALAPPDATA%\Claude-Data\claude_pzs8sxrjxfjjc\
      claude_desktop_config.json (not %APPDATA%\Claude); the `seek` entry was added there
      by hand on 2026-11-29 (backup: claude_desktop_config.json.before-seek.bak) and
      "Connect to the Claude app" now writes there too (needs a rebuild of seek.exe).
- [ ] Maybe package seek-mcp as a Claude Desktop extension (.mcpb) for one-click install.

## Done 2026-11-29 (Claude plugin)
- [x] Control endpoint in Seek (control.rs): off by default, 127.0.0.1 random port, token in
      control.json, Host check, Origin/Sec-Fetch rejected, private tabs excluded, no password typing.
- [x] seek-mcp.exe (src/bin/seek-mcp.rs, 0.6 MB): stdio MCP with list_tabs, open_url, select_tab,
      close_tab, navigate, go, read_page (numbered elements), click, type, scroll, screenshot.
- [x] Settings › Claude: "Let Claude control Seek" + "Connect to the Claude app" (copies
      seek-mcp.exe to %APPDATA%\app.seek.browser so rebuilds don't hit a locked file).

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
