# Status

_Last updated: 2026-11-30_

## Works on the owner's PC (tested)
- Builds with no changes needed beyond the rustls fix; seek.exe 7.1 MB.
- Window, column, new tab page, opening sites, session restore after a normal close,
  history import, filter list download.
- **Passwords** (tested over DevTools on github.com/login, values never read):
  - autofill on a tab's first page (needed `initialization_script`, see decisions);
  - key button in the address field lists the site's logins and fills one;
  - "Save password for …?" card in the column after a sign-in form is sent
    (Save stores it, Not now doesn't, Never here remembers the site);
  - Settings › Passwords lists all 88 imported logins with search, show, copy, edit, delete,
    add, "never saved on" list, and the CSV import.
- **Cards**: vault save/list/delete, Luhn check rejects bad numbers, label "Brand •••• 1234".
  Card button appears when a page reports card fields. Filling a real checkout form is
  untested (same message path as password fill, which works).
- **Shortcut tiles** on the new tab screen and in the Ctrl+T bar (most visited until edited;
  add/edit/remove/reorder; "Bring in Chrome's shortcuts" reads Chrome's `custom_links`).
- **Default browser**: HKCU registration written and verified in the registry; Windows'
  Default apps opens on Seek. The owner still has to click "Set default" there.
- **Claude**: Ctrl+J / Claude button opens claude.ai/new beside the page; pressed again it
  closes the split. Owner must sign in to claude.ai inside Seek once.
- All 13 Settings pages open with no script errors.
- **Claude plugin** (tested by driving seek-mcp.exe over stdio like the Claude app does):
  initialize, tools/list, list_tabs, open_url, read_page, click by text, go back,
  screenshot (~50 KB JPEG), close_tab all work; requests with no/wrong token or an Origin
  header get 403. Registered in the Claude desktop app's config; "Let Claude control Seek"
  is on. Not yet seen working inside the Claude app itself (needs Claude restarted).

## Website
- Download site in `site/` (plain HTML/CSS/JS). Third version (2026-11-30): white, ink and a grey dot grid,
  small Inter type, drawn product UI, quiet scroll motion; the owner's references were searchbrowser.app,
  apple.com and nothing.tech (keep Seek's own wording and look, don't copy theirs). Interactive bits: feature
  picker, "Make it yours" theme demo, full feature list (ALL in app.js), latest releases from GitHub's API.
  logo.png/favicon.png come from assets/logo/seek-icon-1024.png, published by `.github/workflows/pages.yml` to
  https://realdoy.github.io/seek/ on every push to main that touches site/ or bench/.
- Download button asks GitHub's API for the latest release's `-setup.exe` (falls back to the releases page).
- "Vergleich" section draws bars from `bench/results.json` (copied in at deploy, raw main as fallback).
  Shows a "measurements are running" note until that file exists. Never put numbers in the HTML by hand.
  Feature table (ad blocking, open source, usage data, AI assistant, engine) is hand-written: keep it factual.

## Measurements (owner's PC)
- One YouTube tab: ~640 MB total (YouTube ~280 MB, GPU ~290 MB, Seek app ~25 MB, WebView2 browser ~48 MB).
- 5 sites (Wikipedia, Reddit, GitHub, The Verge, YouTube): 1.19 GB right after, 1.21 GB
  after 4 min (GPU 400→510 MB). Tabs hadn't hit the 5-min suspend yet.
- Sleep/suspend savings not yet measured on the real PC.

## Built but not yet confirmed by the owner
- Everything in the list above (owner hasn't tried it yet).
- Spaces, split view, reader, PiP, element hiding, per-site CSS.
