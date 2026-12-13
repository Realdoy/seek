# History

1. Owner shared an old chat about rebuilding Search for Windows; chose Windows only and
   Tauri. Wrote a plan (Claude Doc on the old account).
2. Phase 0 (commit fbd1738): tabbed Tauri browser with lazy tabs, suspend and sleep, bench script.
3. Owner: "nothing like Search, make it better". v0.1 (f1a42a1): command bar, spaces,
   split view, fold, top tabs, settings page, import from Chrome/Edge/Brave/Vivaldi/Opera/
   Firefox, ad blocking, reader, PiP, hide elements, per-site CSS, history, bookmarks.
4. First run on the owner's PC: start-up crash (rustls) fixed (7a22b99). Faint labels on
   glass theme and measure.ps1 on PowerShell 5.1 fixed (d248e34).
5. Password import from CSV + autofill (ba995bd).
6. Owner: "can't use my saved passwords". Found two bugs: Tauri's page script only passes
   strings through `chrome.webview.postMessage` (objects were dropped), and fill.js was
   registered after a tab's first page had started loading. Then built the owner's list:
   passwords page + key button + save prompt, saved cards, new-tab shortcut tiles
   (with Chrome import), default-browser registration, Claude button / Ctrl+J, more settings.
7. Claude plugin: Seek's local control endpoint + seek-mcp.exe, registered with the Claude
   desktop app. Owner turns it on in Settings › Claude. First registration went to the
   wrong config file (Store build of Claude uses Claude-Data); fixed (3ae03ca).
8. "Still can't make Seek default": the registration had landed in the Claude Store app's
   private registry. Seek now installs to %LOCALAPPDATA%\Programs\Seek (install.ps1) and
   registers from outside. Settings/History/Bookmarks got their own window.
- New app icon ("Column"), chosen by the owner from three options. First render was blank;
  re-rendered from the SVG (0f8f91f).
9. 0.2.0: real installer + self-updates (tested 0.2.0 → 0.2.1). 0.3.0: Downloads page,
   site permissions, Chrome extensions (uBlock Origin Lite, Bitwarden tried).
10. 0.4.0: Now playing card; SEEK_DATA_DIR for comparisons. (Its tag points at 7f10bbb because
    main moved during the release; release.ps1 now refuses to publish unpushed work and pins --target.)
11. 1.0.0 (owner: "do everything", onboarding for everyone, new logo): new logo (4f7c975) everywhere,
    welcome tour (shown once to everyone, onboardingDone="1.0.0"), Light default for new users,
    single click switches tabs (mousedown; double-click optional), middle-click closes,
    music auto-pause (tabs + Windows media sessions) + music tab, sign-in popups as real windows,
    program-file downloads no longer hang. Owner chose "1.0 first", comparison runs after.
12. Benchmark (ffb90a0) after fixing compare.ps1 (comma list under -File, Get-Content strings hanging
    ConvertTo-Json, Store-alias Firefox). 1.1.0: tabs switch on release (1.0's mousedown broke dragging),
    drag-out → tab in its own window (reparented, no reload), window draggable from all empty chrome,
    light/glass fixed (window theme follows Seek; Acrylic "Frosted" or Mica "Subtle"), calmer UI,
    tile names/icons, Spotify app in Now playing (Windows media sessions), hidden tabs freeze after
    2 min, old updater temp folders tidied, screenshots in assets/shots.
13. 1.2.0 (owner: "drag out like on Google", "I cannot reorder tabs", "show tabs when I hover", "faster, less
    RAM/GPU/CPU"): full Seek windows (Ctrl+N; a tab dragged out gets its own window with column and tabs,
    dropped on another Seek window it joins it; windows come back with the session). Tab dragging was broken
    by Tauri's file-drop handler on the interface webview (Windows swallows HTML drag and drop); turned off,
    reordering and drag-out tested with real mouse input. Hover card with a page picture. SmartScreen turned
    back on (wry's default switches turned it off). Site styles on a tab's first page, cards into Stripe-type
    payment frames, extension popups see the page you were on, Seek.mcpb for Claude Desktop, perf.ps1 numbers.
    14. 1.2.1: the hover-preview picture used a scaled DevTools capture, which could leave the page drawn tiny in a corner; now a full-size JPEG shrunk by the card.
15. 1.3.0 (owner: "rework the UI a little"): refinement pass in theme.css (one radius scale, softer shadows, active tab with a space-coloured bar, space dot in the title, search icon and key chips on the new-tab screen, command bar/menus fade in, Settings window grey with white groups, reduced-motion respected); shots.ps1 also takes the new-tab screen; assets/shots refreshed.
16. 1.4.0 (owner: "sure, all of them!" / "Yes do all of em!"): Island layout (floating dock + corner buttons as small shaped webviews over the page, auto-hide), tab groups, sleep all other tabs + memory per tab in the hover card, tab search across windows/history/bookmarks (fuzzy), PiP from Now playing, battery saver, reading list (Ctrl+Shift+L), per-site zoom and always-dark, colour picker and any emoji for spaces, crash card (ProcessFailed), full-screen videos fill the window (was missing), compact mode for small screens, separate logins per space (WebView2 profile), translate via Google's proxy (on a click only), sync through a folder (passwords/cards only with a passphrase, PBKDF2 + AES-256-GCM), new-tab looks + your own picture, row animations, every setting in the command bar. PDF: WebView2's viewer has no highlighter; annotation not built.
17. 1.4.1 (owner: "when I open a link in a new tab, it goes straight to that tab; I don't want that"): links opened in a new tab (middle-click, Ctrl+click, context menu, target=_blank, window.open without size) open in the background right after the page that opened them (in order, same group); Settings › Tabs › "Switch to new tabs opened from links" (off). Ctrl+T / command bar tabs and sign-in popups unchanged.
    Also in 1.4.1: a search box at the top of the Settings sidebar (Ctrl+F or just type; Esc clears; matches names, help text and keywords; Enter jumps to the row and flashes it).
18. 1.4.2 (owner picked "test on my PC, then release"): "do I have the Seek plugin on Claude? If a Seek user uses Claude inside Seek, ask them to
    download the Seek X Claude plugin". Confirmed installed on the owner's Claude desktop app; added the
    optional "Get the Seek plugin for Claude?" card.
19. 1.5.0 (owner shared lite.ego.app: "I want Seek to be kind of like that but better", then "every feature, and not
    only for Claude users but also Codex etc."): agents' own spaces (any MCP agent works in the background in a
    space named after it), card with Watch / Take over / Stop, reading frames and web components, run_steps and
    wait tools, Settings › AI agents with Connect for the Claude app, Claude Code, Codex and Cursor. Two test rounds
    on the owner's PC in a throwaway profile. Still to come (told to the owner): 1.6 Chrome cookie import + ask an
    agent from Ctrl+K, 1.7 a `seek` command + skill for terminal agents, then saved routines.
20. Owner: "passwords are sometimes not working" (2026-12-13). Fixed sign-in popups, frames, two-step sign-ins,
    forms a site empties on start-up, autofocused fields, script sign-ins and same-site matching. See status.md.
