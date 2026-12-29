# Seek on Linux and the Mac

Owner, 2026-12-22: "can u make it usable for linux and mac too?" On main since 2.0.1.
**Released on the v2.0.0, v2.0.1, v2.0.2, v2.1.0, v2.1.2, v2.1.3, v2.1.4, v2.2.0, v2.2.1, v2.2.2, v2.2.3, v2.2.4, v2.2.5, v2.2.6, v2.3.0, v2.3.1 and v2.4.0 pages** (owner's word, 2026-12-22: "publish everything"), Windows' files unchanged:
- Linux .deb: all of tools/smoke passes on Ubuntu 22.04 and 24.04. The .rpm too, on Fedora 43 (2026-12-23, with the code for 2.2).
- Mac beta (one .dmg for Intel and Apple chips): all of tools/smoke passes on GitHub's Macs, Intel (macOS 15) and Apple
  chip (macOS 26). Nobody has used it by hand yet.

Files go up through `.github/publish-desktop.json` and its workflow, because cloud sessions may not edit releases
themselves. The owner said yes to that for 2.0.0, 2.0.1, 2.0.2, 2.1.0, 2.1.2, 2.1.3, 2.1.4 and 2.2.0; ask again for another release. `try-mac.yml` tries a finished Mac
build on Apple chips. The AppImage (86 MB) isn't released.
A push to main cancels the build running there, and Mac builds take 25 minutes or more. So start "linux and mac" by hand
(workflow_dispatch) on a branch of its own at the release's commit, and publish from that run.
Never make a new "latest" release without latest.json: Windows' updates read it there. The Windows Seek keeps WebView2 and is not meant to change.

## How it's built
- `src/webview2.rs`: shared code, plus `imp`: WebView2 on Windows, `webkitgtk.rs` on Linux, `wkwebview.rs` on the Mac.
  `mod webkit` in it holds what the two WebKit ones share.
- Seek's page scripts (fill, picker, find) run in a script world of their own, "seek", over a small stand-in for
  `chrome.webview`. Messages from that world and from the page's world have **different names** (`seek`, `seekPage`):
  WebKitGTK doesn't tell a listener the world, and a page must never be able to ask for passwords as Seek's script.
- Ads: EasyList and EasyPrivacy are turned into WebKit's own content-blocker rules (adblock's `content-blocking`)
  and compiled once into `shield-webkit/` in the data folder. WebKit does the blocking; no Rust code runs per request.
- Passwords and cards: a random key in the system's keyring (Secret Service / Keychain), `vault.rs`. No keyring: Seek
  says so and saves nothing. Test copies (SEEK_DATA_DIR) use `test-vault.key` instead.
- `os.rs`: every folder and "open this file" per system. `tauri.windows.conf.json`: what only Windows' bundle has.
- Find on page: `scripts/find.js`, because WebKit's own search also finds the words in the find box.
- wry answers "where does this download go?" itself (the folder Seek was started from); `take_over` in webkitgtk.rs
  removes that. WebKitGTK doesn't say a new window has a size, so a small script in the page does (`POPUP_JS`).

## Trying it on Linux
`libwebkit2gtk-4.1-dev` and friends, `cargo build` in src-tauri. Without a screen: Xvfb, a D-Bus session,
`SEEK_DATA_DIR`, `LIBGL_ALWAYS_SOFTWARE=1`; `claudeControl` on and control.json drive the tabs.
The Windows check from Linux needs a file at `target/release/seek-mcp.exe` (any).

## The Mac
- `wkwebview.rs`. Seek's own navigation and question delegates stand in front of wry's and pass on what they don't use.
- Cmd is Ctrl: one key monitor in Rust, and `ui/os.js` for Seek's own interface (also "PC" -> "Mac", Ctrl+ -> ⌘).
- `browser::frame`: the Mac keeps its own three window buttons (title bar laid over the page, `.macos` in theme.css).
- `own_storage`: cookies and logins per profile and test copy, by an id made from the data folder. Needs macOS 14.
- `main.rs`: the menu bar (copy and paste need it) and links from other apps (`handed_over`).
- The app is signed "ad hoc", not with a paid Apple Developer account. A downloaded copy is stopped by macOS until it's
  allowed under System Settings > Privacy & Security.
- From Linux only `cargo check --target aarch64-apple-darwin` works, with a stand-in `cc` that writes empty files.

## Trust: what is free and what isn't (looked up 2026-12-28)
- macOS shows "Apple could not verify..." for a downloaded app that isn't notarized. Notarizing needs Apple's Developer Program (99 dollars a
  year). The fee waiver is for charities, schools and governments, not for one person. The owner won't pay, so the warning on the .dmg stays.
- The free way round it is not to download with a browser: `site/mac.sh` (`curl -fsSL https://realdoy.github.io/seek/mac.sh | sh`). macOS marks only what
  browsers and mail save, so Seek opens without a question. The script takes the address from latest.json and checks the app is whole.
  It installs latest.json's Mac version, so `tools/mac-update.ps1` after a release matters for it too.
- Not free either: passkeys in websites (Apple gives browsers that right only with a paid account).
- The Keychain: macOS lets only the program that made an item read it, and for an app without a paid signature every version is another program.
  `vault.rs`: a second item, "Seek passwords (this version)", always belongs to the version in use; at an update the old Seek gives
  the key to the new one (`hand_over`, `seek --take-key`, a pipe). The first item is never changed: it's the way back. The first update from a Seek
  without this still asks once.
- Camera, microphone, location and local network: macOS may ask again after an update, for the same reason. A fixed rule ("anything called
  app.seek.browser") would stop that, but then any program could use Seek's camera permission. So not done.

## Pages that don't come, sign-in boxes, other apps (`wkwebview.rs`, 2026-12-28)
WebKit does nothing by itself for these, and neither does wry: `lost_page` puts an empty page with the address in place (`loadSimulatedRequest`) and shows
Seek's card (`page_failed`, as on Windows); `sign_in` asks for a name and password (routers, proxies); `other_app` opens mailto:, tel:, zoommtg:.
Tried by tools/smoke/mac.py (mac-update.yml).

## Import from Safari (2.0.1, `safari.rs`)
macOS lets no app read Safari's files or passwords, so Seek reads the zip Safari exports (File > Export Browsing Data to
File). File names inside are localized: files are known by their content. Settings > Import takes it on every system. On
macOS 27 "Open Safari" opens the export window itself (`SFSafariSettings`, untested). Send files to Rust as base64:
Seek's CSP makes Tauri's bridge fall back to JSON, so raw bytes don't arrive as bytes.

## Builds and the test that runs by itself
`.github/workflows/desktop.yml` builds deb, rpm, AppImage and a universal dmg, starts Seek on both systems and runs
`tools/smoke/smoke.py` (ads, icon, typing, downloads, back, screenshots, a real site). Pictures and installers are the
run's artifacts. Same test here: `python3 tools/smoke/smoke.py src-tauri/target/debug/seek /tmp/pictures`.

## The sandbox on Linux
`sandbox_pages` turns on WebKitGTK's sandbox when bubblewrap can start one. Not in the AppImage, where its paths are wrong.

## The Mac updates itself (from 2.1.5, `updater.rs`)
Owner, 2026-12-23: "also mac cannot find the new updates". latest.json only named the Windows file. Now "linux and mac" also makes
`Seek_<version>_mac.app.tar.gz` (in the seek-mac artifacts). To release it:
1. `release.ps1` as always. 2. Put the .dmg and that .app.tar.gz in `.github/publish-desktop.json`.
3. On the owner's PC, where the key is: `tools\mac-update.ps1 -Tag v2.1.5`. It signs the file and adds `darwin-aarch64` and `darwin-x86_64`
to latest.json. Without step 3 the Mac says "no newer Seek yet", nothing else breaks.
2.1.4 and older on the Mac take such an update too, but don't restart by themselves: quit and open Seek once.
macOS may ask for the Keychain again after an update (the app isn't signed with a paid account, so it looks like another app).

## Chrome extensions on the Mac (from 2.1.5, `macext.rs`, macOS 15.4)
Owner, 2026-12-23: "on mac you cannot use chrome", meaning extensions. WebKit's WKWebExtension runs them; extensions.rs downloads them as on Windows.
A page gets them only if they were on when it was made (`equip`), so after the first one is added, tabs that are open need a restart of Seek.
Not there: their items in the right-click menu, their keyboard shortcuts, native apps, side panels, private tabs. Extensions see one window with all tabs.

`mac-update.yml` tries both on real Macs with debug builds (tools/smoke/update.py, tools/smoke/extensions.py).

## Linux updates itself (from 2.2, `install_package` in updater.rs)
As the Mac: the same `tools\mac-update.ps1` also signs `Seek_<version>_amd64.deb` and `Seek-<version>-1.x86_64.rpm` when they are on the
release and adds `linux-x86_64-deb` and `linux-x86_64-rpm`. Seek knows which package it came from (Tauri writes that into the program),
asks for your password through pkexec, installs it with apt-get or rpm and starts again. 2.1.4 and older on Linux take it too, in Tauri's own way.
Tried with tools/smoke/update-linux.py (mac-update.yml, job "linux"): a stand-in types the password.

## Trying Fedora without a Fedora PC
`docker run fedora:43`, `dnf install` the .rpm with xorg-x11-server-Xvfb openbox dbus-x11 xdotool setxkbmap xkbcomp ImageMagick xprop wmctrl,
then tools/smoke/smoke.py as on Ubuntu.

## Not there, compared with Windows
- Chrome extensions on Linux (WebKitGTK has none); memory per tab; website notifications and music from other apps on the Mac;
  "is it you?" before a password on Linux.

2.2.0 is the first release whose latest.json has the Mac and Linux entries (`mac-update.ps1`, 2026-12-24; its .rpm check was wrong until 42a5713).
