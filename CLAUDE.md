# Seek: notes for Claude

Read `docs/handoff/` before doing anything. Start with `docs/handoff/README.md`.

## Who and what
- Owner: Realdoy (GitHub). Not technical: do the work for them, explain results in
  plain words, keep any steps they must take very short. They're in Luxembourg (CET).
- Seek is the owner's **main daily browser** for their Windows PC. It started as a
  Windows take on Search (searchbrowser.app, github.com/driceroland/Search, MIT, Mac only).
  Search is design inspiration only; no code is copied.

## Priorities, in order
1. **Lowest RAM and disk use.** Measure, don't guess (`bench/measure.ps1`).
2. Minimal but polished UI. The owner compares it to Chrome and Search and wants it nicer.
3. Everything Search has, plus lots of customisation.
4. Works as a full main browser: import from Chrome, passwords, cards, default browser.

## How to work here
- The released Seek is the Windows one (Tauri 2 + WebView2, MSVC). Linux and Mac versions: docs/handoff/linux-mac.md
  (they build and run on their own systems). For Windows, from Linux you can only
  `cargo check --target x86_64-pc-windows-msvc --no-default-features` in `src-tauri`
  (rusqlite needs MSVC, so the `import-history` feature is off there).
- To really test, use the owner's PC (Remote Control session): repo at
  `C:\Users\numah\seek`, build `cargo build --release` in `src-tauri` (~3-4 min),
  Ship with `release.ps1` (signed installer + GitHub Release; installed Seeks update
  themselves) and `install.ps1` to install it here now. The owner runs Seek from
  `%LOCALAPPDATA%\Seek\seek.exe` (Start menu / desktop shortcut). See docs/handoff/todo.md.
- The Claude app's terminal is inside a Store-app container: registry writes from there
  don't reach Windows. Start things that must touch the real registry via WMI
  (install.ps1 does), and prefer launching Seek through it too.
- Commit as `Realdoy <125243051+Realdoy@users.noreply.github.com>` (never another name).
- Push to `main` on Realdoy/seek is approved. No PRs unless asked.
- **Update `docs/handoff/` with every push** (status, decisions, to-do).
