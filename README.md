<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo/brand/horizontal-white.svg">
    <img src="assets/logo/brand/horizontal-black.svg" alt="Seek" height="64">
  </picture>
</p>
<p align="center"><b>Browse your way.</b></p>

# Seek Browser for Windows, Linux and Mac (beta)

**Website and download: [realdoy.github.io/seek](https://realdoy.github.io/seek/)** ·
[Latest release](https://github.com/Realdoy/seek/releases/latest)

Seek is a small, quiet, free and open-source web browser for Windows 10 and 11: a column of tabs on the left, the page on
the right, and very little else. Built with [Tauri 2](https://tauri.app) and
the WebView2 engine that already ships with Windows, so nothing big is
installed and tabs you aren't using give their memory back.

Inspired by [Search](https://github.com/driceroland/Search) for the Mac (MIT) and by
[Arc](https://arc.net/) from The Browser Company (the Arc style layout, spaces and pinned tiles).
No code is shared with either; they're design inspiration only.

**Seek × BitBoxBusiness:** the liquid glass on Seek's menus, search and new tab is
[Liquid Glass](https://github.com/BitBoxBusiness/liquid-glass) by [BitBoxBusiness](https://github.com/BitBoxBusiness).
Its files in `ui/liquid-glass/` are theirs, under their own MIT licence.

The licences of everything built into Seek: [licences.txt](ui/licences.txt). What leaves your computer:
[privacy](https://realdoy.github.io/seek/privacy.html). Other names and logos belong to their owners, who aren't connected to Seek.

**Status:** in daily use, new versions often, updates itself. See the [releases](https://github.com/Realdoy/seek/releases).

Seek is free. If you like it, you can [buy us a coffee](https://ko-fi.com/realdoy).

## Features

- **Column of tabs** (or a top tab strip, left or right side, adjustable width),
  pinned sites as tiles. A new tab shows the Start page (clock, search field, shortcuts); just start typing.
- **Command bar** (`Ctrl+T` / `Ctrl+L`, `Ctrl+K` for open tabs): search, open tabs, bookmarks, history
  and every action in one place, with suggestions as you type.
- **Spaces**: separate sets of tabs with their own name, emoji and colour.
  Switch with the dots at the bottom, `Ctrl+Shift+1…9`, `Ctrl+Alt+Up/Down`, or a sideways scroll.
- **Profiles**, like Chrome's: each has its own tabs, history, bookmarks, passwords, extensions and logins.
  Switch with the round face in the column, `Ctrl+Shift+U` or `Ctrl+K`: it opens in the
  same window. A closed profile uses no memory.
  Give each one a photo, avatar, emoji or initials, a colour, theme and wallpaper; reorder, favourite and duplicate them.
- **Split view**: two tabs side by side (`Ctrl+?` or right-click a tab), drag the handle to resize.
- **Fold the column** (`Ctrl+S`) for a full-width page; it peeks out at the edge.
  `Ctrl+Shift+S` swaps between the column and a top tab strip.
- **Ad and tracker blocking** built in (EasyList + EasyPrivacy, updated weekly).
- **Hide anything on a page for good** (`Ctrl+Shift+H`): click as many things as you like,
  arrow keys for a bigger/smaller box, Shift+click hides everything like it, undo; listed by
  name in the page menu to show again. Plus **custom CSS per site**.
- **Reader mode** (`Ctrl+Shift+R`), **picture in picture** (`Ctrl+Shift+P`),
  mute a tab (`Ctrl+Shift+M`), private tabs (`Ctrl+Shift+N`).
- **Import** bookmarks, history and passwords from Chrome, Edge, Brave, Vivaldi, Opera (also GX and Air, with Speed Dial and every profile) and Firefox.
- **History** (`Ctrl+H` / `Ctrl+Y`) and **bookmarks** (`Ctrl+D`) panels.
- **Settings** (`Ctrl+,`): light/dark/system theme, accent colour, Mica glass,
  density, corners, font, layout, search engine (or your own), HTTPS first,
  dark pages, password saving, session restore, how fast tabs sleep, closing old tabs.
- **Liquid glass**: menus, the command bar and the new tab bend the page behind them (Settings › Appearance).
- **Low memory**: tabs not on screen are lowered, then frozen, then put to
  sleep (sooner / normal / later / never). Audible, pinned and "keep awake"
  tabs are spared.
- Can be set as your default browser (Settings › About).

## Limitations

- Passwords come straight over from Opera, Brave and Vivaldi (and older Chrome/Edge).
  New Chrome and Edge lock their saved passwords to themselves ("app-bound"), so for
  those use the browser's export file (Settings › Import › Passwords).
  Seek keeps them encrypted for your Windows account and fills them in on sign-in pages.
- Spaces share cookies and logins unless you turn on "Separate logins"; private tabs and profiles don't.
- No extensions.
- Built on Tauri's multi-webview support, which Tauri still marks unstable.

## Shortcuts

`Ctrl+T` new tab, `Ctrl+Shift+N` private tab, `Ctrl+W` close, `Ctrl+Shift+T` reopen,
`Ctrl+L` address, `Ctrl+K` find a tab, `Ctrl+Tab` / `Ctrl+Shift+Tab` next / previous,
`Ctrl+1…9` tab by number, `Ctrl+D` bookmark, `Ctrl+Shift+D` duplicate,
`Ctrl+Shift+C` copy address, `Ctrl+,` settings. The full list is in Settings › Shortcuts.

## Update

```powershell
git pull
cd src-tauri
cargo run --release
```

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

Linux and the Mac (beta) use the system's WebKit instead: `cargo run` in `src-tauri` works there too,
on Linux after installing `libwebkit2gtk-4.1-dev libssl-dev librsvg2-dev`. See [linux-mac.md](docs/handoff/linux-mac.md).

## Measuring memory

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
  keys.rs        keyboard shortcuts you can change (keys.json, one lookup table)
  omnibox.rs     address or search
  suggest.rs     command bar suggestions
  session.rs     session.json
  settings.rs    settings.json
  profiles.rs    profiles: one seek.exe and one set of folders each
  swap.rs        profiles taking turns in one window
  history.rs, bookmarks.rs, sites.rs   your data, as JSON in the app folder
  permissions.rs                        what websites and AI apps may do
  shield.rs      ad and tracker blocking
  import.rs      import from other browsers
  commands.rs    what the interface may call
  bench.rs       opens bench/sites.txt in turn, for measuring
ui/              the interface: index.html, theme.css, app.js, palette.js, panels.js, icons.js,
                 dismiss.js (how anything temporary closes)
                 customisation: look.js (settings -> colours, sizes, shapes), toolbar.js (button places),
                 customise.js (the Appearance, Layout, Toolbar and Tab looks pages), custom.css
bench/           measure.ps1, sites.txt
```

Pages in tabs can't call into Seek: only the `ui` webview has permissions
(`src-tauri/capabilities/default.json`).
