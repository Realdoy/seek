<p align="center">
  <a href="https://seek.lu/seek/"><img src="assets/banner/banner-1800x720.jpg" alt="Seek. Browse your way." width="100%"></a>
</p>

<h1 align="center">Seek Browser for Windows, Linux and Mac</h1>

<p align="center">
  A small, quiet, free and open-source web browser.<br>
  Your tabs in a column, the page beside them, and very little else.
</p>

<p align="center">
  <a href="https://github.com/Realdoy/seek/releases/latest"><img src="https://img.shields.io/github/v/release/Realdoy/seek?label=latest&color=5b6cff" alt="Latest version"></a>
  <img src="https://img.shields.io/badge/Windows%20%C2%B7%20Linux%20%C2%B7%20Mac%20beta-19232c" alt="Windows, Linux, Mac beta">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-MIT-30a46c" alt="MIT licence"></a>
</p>

<p align="center">
  <b><a href="https://github.com/Realdoy/seek/releases/latest">Download</a></b> ·
  <a href="https://seek.lu/seek/">Website</a> ·
  <a href="https://seek.lu/seek/skins.html">Skins</a> ·
  <a href="https://discord.gg/Snkk3RZRbJ">Discord</a> ·
  <a href="https://www.youtube.com/channel/UCx6TN0VrJSPaYgSA88eUklw">YouTube</a> ·
  <a href="https://www.instagram.com/seek_browser/">Instagram</a> ·
  <a href="mailto:support@seek.lu">support@seek.lu</a> ·
  <a href="https://ko-fi.com/realdoy">Buy us a coffee</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="site/shots/dark-side.webp">
  <img src="site/shots/light-side.webp" alt="Seek with its tabs in a column on the left and a Wikipedia page on the right" width="100%">
</picture>

## Download

Get it from the **[latest release](https://github.com/Realdoy/seek/releases/latest)**.

| | File | Good to know |
|---|---|---|
| **Windows** 10 and 11 | `…x64-setup.exe` (about 4 MB) | Seek is new, so Windows may say "Windows protected your PC". Choose **More info**, then **Run anyway**. Updates itself. |
| **Linux** | `…amd64.deb` or `….rpm` | The .deb is for Ubuntu 22.04 or newer. The .rpm is for Fedora. |
| **Mac** (beta) | `…mac_beta.dmg` | macOS 14 or newer. Your Mac blocks it the first time: choose **Open Anyway** in System Settings › Privacy & Security. Or install it without that warning: paste `curl -fsSL https://realdoy.github.io/seek/mac.sh \| sh` into Terminal ([what it does](site/mac.sh)). |

The welcome tour brings over your bookmarks, history and passwords from Chrome, Edge, Brave, Vivaldi, Opera or Firefox.

## A look around

<table>
  <tr>
    <td width="50%" valign="top">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="site/shots/dark-split.webp">
  <img src="site/shots/light-split.webp" alt="Two pages side by side in Seek" width="100%">
</picture>
<br><b>Split view.</b> Two pages side by side. <code>Ctrl+Shift+/</code>
    </td>
    <td width="50%" valign="top">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="site/shots/dark-command-bar.webp">
  <img src="site/shots/light-command-bar.webp" alt="The command bar with recent pages and actions" width="100%">
</picture>
<br><b>Command bar.</b> Search, open tabs, history and every action in one place. <code>Ctrl+T</code>
    </td>
  </tr>
  <tr>
    <td valign="top">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="site/shots/dark-groups.webp">
  <img src="site/shots/light-groups.webp" alt="A named tab group in the column" width="100%">
</picture>
<br><b>Tab groups.</b> Links you open in a new tab are grouped with the page they came from.
    </td>
    <td valign="top">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="site/shots/dark-island.webp">
  <img src="site/shots/light-island.webp" alt="Seek with one floating bar at the bottom of a full-width page" width="100%">
</picture>
<br><b>Your layout.</b> Tabs on the side, on top, or in one floating bar.
    </td>
  </tr>
</table>

### Make it yours

Put on a skin with one click, or make your own and share it in the [marketplace](https://seek.lu/seek/skins.html).

<img src="assets/readme/skins.webp" alt="Six skins: Neon Night, Sakura, Deep Forest, Dunes, Stargazer and Lagoon" width="100%">

<table>
  <tr>
    <td width="50%" valign="top">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/readme/dark-edit.webp">
  <img src="assets/readme/light-edit.webp" alt="Edit mode, with an outline around every part of Seek" width="100%">
</picture>
<br><b>Edit mode.</b> Drag and resize the parts of Seek. Right-click an empty spot in the sidebar.
    </td>
    <td width="50%" valign="top">
<img src="assets/readme/christmas.webp" alt="Seek's new tab at Christmas, with lights, a tree and snow" width="100%">
<br><b>Holidays.</b> Christmas and New Year looks come and go by date. You can turn them off.
    </td>
  </tr>
</table>

## What's in it

**Tabs**
- **Spaces**: separate sets of tabs, each with its own name, emoji and colour.
- **Profiles**, like Chrome's: each has its own tabs, history, bookmarks, passwords and logins, and opens in the same window.
- **Tabs that sleep**: ones you aren't using give their memory back. Playing, pinned and "keep awake" tabs are spared.
- **Fold the column** (`Ctrl+S`) for a full-width page. It peeks out at the edge.
- **Private tabs** (`Ctrl+Shift+N`).

**Pages**
- **Ad and tracker blocking** built in (EasyList and EasyPrivacy, updated weekly).
- **Hide anything on a page for good** (`Ctrl+Shift+H`): point at it and it's gone. Plus your own CSS per site.
- **Reading mode** (`Ctrl+Shift+R`) and **floating video** (`Ctrl+Shift+P`).
- **Website broken?** Right-click the page and Seek loads it again without the ad blocker, and remembers that for the site.
- **Chrome extensions** on Windows, and on macOS 15.4 or newer (not every one works there): paste a Chrome Web Store link.

**Everyday**
- **Passwords and cards**, encrypted on your computer and filled in for you.
- **Your AI, if you want one** (`Ctrl+J`): Claude, ChatGPT, Gemini or Perplexity, in its own window or beside the page. You can turn it off.
- **Check with VirusTotal**: right-click a link or a download.
- **Liquid Glass** on Windows: menus, search and the new tab bend the page behind them.

## Light on memory

The same ten websites open in each browser, on a real Windows 11 PC. Less is better.

| | Memory, 10 tabs | Space on disk |
|---|---:|---:|
| **Seek 1.3.0** | **1,645 MB** | **9 MB** |
| Chrome 158 | 2,053 MB | 525 MB |
| Brave 158 | 2,068 MB | 1,100 MB |
| Opera 141 | 2,177 MB | 478 MB |
| Firefox 137 | 3,044 MB | 303 MB |

<sub>Measured on 1 December 2026, with a fresh profile and no extensions. Seek and Brave block ads by default, which lowers memory on some sites.
Seek's size leaves out Microsoft's WebView2 (about 1.1 GB), which is already part of Windows. All numbers and how they were made: [results.json](site/results.json).</sub>

## Shortcuts

| | | | |
|---|---|---|---|
| `Ctrl+T` | New tab | `Ctrl+K` | Find a tab |
| `Ctrl+W` | Close tab | `Ctrl+L` | Address |
| `Ctrl+Shift+T` | Reopen closed tab | `Ctrl+D` | Bookmark |
| `Ctrl+Tab` | Next tab | `Ctrl+H` | History |
| `Ctrl+1…9` | Tab by number | `Ctrl+Shift+J` | Downloads |
| `Ctrl+Shift+1…9` | Space by number | `Ctrl+Shift+U` | Switch profile |
| `Ctrl+S` | Fold the column | `Ctrl+,` | Settings |

See them all, and change them, in Settings › General › Shortcuts. On a Mac, Ctrl is ⌘.

## Good to know

- New Chrome and Edge lock their saved passwords to themselves. For those, use the browser's export file (Settings › General › Import).
- Spaces share cookies and logins unless you turn on "Separate logins". Profiles and private tabs don't.
- Liquid Glass is only on Windows, and Chrome extensions aren't on Linux yet.

## For developers

Seek is written in Rust with [Tauri 2](https://tauri.app). It uses the web engine already on your computer: WebView2 on Windows, WebKit on Linux and the Mac.
The interface is plain HTML, CSS and JavaScript.

<details>
<summary><b>Build and run it yourself</b></summary>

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

To update your copy, run `git pull` and build again.

</details>

<details>
<summary><b>Measure memory</b></summary>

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

</details>

<details>
<summary><b>Where things are in the code</b></summary>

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
  winplace.rs    where the windows were, for next time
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

</details>

## Thanks and licence

- **Seek × This-is-NOREAL:** the liquid glass in Seek is [Liquid Glass](https://github.com/This-is-NOREAL/liquid-glass) by
  [This-is-NOREAL](https://github.com/This-is-NOREAL). Its files in `ui/liquid-glass/` are theirs, under their own MIT licence.
- Inspired by [Search](https://github.com/driceroland/Search) for the Mac (MIT) and by [Arc](https://arc.net/) from The Browser Company
  (the Arc style layout, spaces and pinned tiles). No code is shared with either; they're design inspiration only.
- Seek is under the [MIT licence](LICENSE). The licences of everything built into it: [licences.txt](ui/licences.txt).
  What leaves your computer: [privacy](https://seek.lu/seek/privacy.html).
- Other names and logos belong to their owners, who aren't connected to Seek.
