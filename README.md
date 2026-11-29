# Seek

A small, quiet browser for Windows: a column of tabs on the left, the page on
the right, and very little else. Built with [Tauri 2](https://tauri.app) and
the WebView2 engine that already ships with Windows, so nothing big is
installed and tabs you aren't using give their memory back.

Inspired by [Search](https://github.com/driceroland/Search) for the Mac (MIT).
No code is shared; Search's design is the blueprint.

**Status: Phase 0.** This build exists to answer two questions before the real
work starts: does Tauri's multi-webview support hold up as a tabbed browser,
and how much memory and disk does it really take?

## What works now

- One window: the column (Seek's own interface) and the page of the tab in front.
- The one field: an address goes there (HTTPS first), anything else is searched.
- Tabs: open, close, switch, pin (right-click a tab), reopen closed.
- Tabs from last time come back without loading. Only the one you were on loads.
- Tab lifecycle, every tab not on screen:
  - hidden: memory target set to low
  - after 5 minutes: suspended (scripts and timers frozen, instant to come back)
  - after 30 minutes: asleep (webview closed; reloads when clicked)
  - never while playing sound; pins are suspended but never put to sleep
- Links that want a new window open as a new tab.
- Shortcuts: `Ctrl+T` new tab, `Ctrl+L` field, `Ctrl+W` close, `Ctrl+Shift+T`
  reopen, `Ctrl+Tab` / `Ctrl+Shift+Tab` next and previous, `Alt+Left/Right`, `F5`.

## Build and run

You need [Rust](https://rustup.rs) with the MSVC toolchain (Visual Studio Build
Tools with "Desktop development with C++"). Windows 10 or 11 already has WebView2.
No Node.js is needed: the interface is plain HTML, CSS and JavaScript.

```powershell
cd src-tauri
cargo run                 # debug build, opens Seek
cargo build --release     # small optimised seek.exe in target\release
```

For an installer, install the Tauri CLI once with `cargo install tauri-cli --version "^2"`,
then run `cargo tauri build` in `src-tauri`; it lands in `target\release\bundle\nsis`.

## Phase 0 measurements

1. Build the release: `cargo build --release` in `src-tauri`.
2. At rest: start `target\release\seek.exe`, close any restored tabs, wait 30 s, then in
   another PowerShell window run `powershell -ExecutionPolicy Bypass -File bench\measure.ps1`.
3. 20 heavy pages, all awake: set `$env:SEEK_BENCH_SITES = "$PWD\..\bench\sites.txt"`
   and short waits so the test doesn't take an hour:
   `$env:SEEK_SUSPEND_SECS = 60; $env:SEEK_SLEEP_SECS = 600`, then start
   `target\release\seek.exe`. It opens the 20 sites in turn (about 2 minutes);
   run `measure.ps1` right after "all sites opened".
4. Frozen: wait another minute (all but the front tab suspended), run it again.
5. Asleep: set `$env:SEEK_SLEEP_SECS = 120` before starting instead, wait 3 minutes
   after the last site opened, run it again.

Write down: seek.exe size, installer size, total private memory at rest, with
20 awake, 19 frozen and 19 asleep, and whether "WebView2 browser process(es)" says 1.

Targets from the plan: installer under 10 MB, under 100 MB at rest, under 600 MB
with 19 of 20 heavy tabs asleep.

## Layout

```
src-tauri/src/
  main.rs        window, interface webview, start-up
  browser.rs     the tabs, which is in front, where pages go
  tab.rs         one tab and its states
  lifecycle.rs   hidden -> suspended -> asleep
  webview2.rs    raw WebView2 calls (memory level, suspend, audio, keys)
  omnibox.rs     address or search
  session.rs     session.json
  commands.rs    what the interface may call
  bench.rs       opens bench/sites.txt in turn, for measuring
ui/              the column: index.html, theme.css, app.js
bench/           measure.ps1, sites.txt
```

Pages in tabs can't call into Seek: only the `ui` webview has permissions
(`src-tauri/capabilities/default.json`).
