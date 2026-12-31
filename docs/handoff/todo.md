# To do

## Mac: extensions on macOS 26 (status.md top, not released)
- [ ] In the next release notes (Mac): extensions no longer stop to ask about sites when they only list your tabs; an ad blocker's rules stay on while they change.

## Discord Rich Presence (status.md top)
- [ ] On the PC: Settings > Privacy > Discord on, with the Discord app open: the profile shows Seek Browser; YouTube and Chess.com by name; a private tab only "Browsing the web"; off: gone.
- [x] In the 2.6.0 release notes.

## Extensions page, developer mode (status.md top, not released)
- [x] In the 2.6.0 release notes.
- [ ] On the PC after it: PreMiD's link opens Seek's page; Developer mode > Choose folder: Windows' box comes up in front, an extension loads.

## Each tab's own volume (status.md top)
- [x] In the 2.6.0 release notes.
- [ ] On the PC after it: YouTube, Spotify and a game (chess.com) each at another volume.

## Hosting on host.seek.lu (status.md top)
- [ ] Hosting: Stripe subscriptions (the owner couldn't open a PayPal account) and customers' own domains are built and tested against stand-ins only. Needs the owner: a Stripe live key (Checkout Sessions write, Subscriptions write, Invoices read), Cloudflare for SaaS switched on, a Cloudflare token, then keys.sh on the server. Then: fallback origin customers.seek.lu, tunnel catch-all, one real payment and one real domain as a test.
- [x] Hosting tested live 2026-12-30: upload, email to support@seek.lu, owner approval, site online. Test site seek-test2 can be deleted.
- [ ] Minecraft servers that start by themselves, once the home server has its 32 GB of RAM.
- [ ] Legal notice: the draft is realdoy.github.io PR 7. Owner: business permit first, then the yellow details, then merge and add the links (status.md top).
- [ ] Delete customer emails and backups after 1 year, as the privacy page promises.
- [ ] Before taking money: terms of sale with the 14-day right of withdrawal, and a link to the legal notice on host.seek.lu.

## Save password when the server isn't found (2.5.1)
- [x] Included in the 2.5.1 release notes.
- [ ] On the PC: is Tailscale on? Settings > Passwords > Update now: works again, or which address does it say?

## New look for seek.lu (status.md top)
- [ ] Owner: the home page offers a paid service. Business permit and a legal notice (name, address) on the page: check before the first customer.
- [ ] Watch whether "seek browser" on Google suffers from the new home page title.

## Bitwarden's warning about pages (2.5.1)
- [x] Included in the 2.5.1 release notes.
- [ ] On the PC after it: Roblox's authenticator step with Claude at work and Bitwarden on: no warning, Bitwarden's menu stays.

## Seek's own extension store (in 2.5.0)
- [x] Release notes: docs/release-notes-2.5.0.md.
- [ ] After it is on main: open the store in a real Seek (it reads main), add Video Speed and No Shorts, look at the real YouTube.
- [ ] Try the suggestion form once for real (an issue, then the label `approved`).
- [ ] Maybe: a page for the store on seek.lu, like skins.html.

## Extensions made better (status.md top, in 2.4.0)
- [ ] On the owner's PC: Bitwarden's popup from the puzzle and from a pin, at the screen's own scale and on a second screen; pin, unpin; the card on a store page.
- [ ] Not there on Windows: buttons without a popup (`action.onClicked`), extensions' keyboard shortcuts, side panels.

## Extension windows, Save card (status.md top, in 2.3.1)
- [ ] On the PC, 2.3.1: Bitwarden on, pay with PayPal, "Einloggen": a small Bitwarden window in front; unlock and go on, or close it and Windows asks.
- [ ] Saving a password at the owner's Vaultwarden: what does the card say if it fails? (Is the server connected in Settings > Passwords?)

## Downloads button always there (status.md top, in 2.3.1)
- [ ] On the PC after the next release: the arrow is at the bottom of the side bar right after starting; press it: the card opens.
- [x] A line about it in the release notes (2.3.1).

## Closing and opening again (status.md top, in 2.3.0)
- [ ] On the PC after 2.3.0: close Seek and open it at once, a few times; move it, make it small, maximize it: it comes back like that. With two screens too.
## Websites in the Windows taskbar (status.md top, in 2.3.0)
- [ ] On the PC after 2.3.0: right-click a tab > Pin to Windows taskbar: Windows asks, Yes, the site's icon is there and sharp; press it with Seek open and closed.
- [x] The release notes have a line about it (2.3.0).

## Your own Vaultwarden (vaultwarden.md, in 2.3.0)
- [ ] On the PC: connect the owner's server in Settings > Passwords, a site fills in, save a new login, it's in the vault. Restart Seek: still connected.
- [x] The release notes have a line about it (2.3.0).

## seek.lu (status.md top, in 2.3.0)
- [ ] Google Search Console: seek.lu is verified by DNS (keep that TXT record) and its three sitemaps were read on 2026-12-28 (2, 4 and 2 pages). Look from 30 December which pages are indexed.
- [x] In 2.3.0's notes: the website and support@seek.lu are in Settings > About.

## Every update says what's new (status.md top, in 2.2.6)
- [ ] On the PC, 2.2.6: the card "New in Seek X" is there after the restart, OK closes it, and it stays away.

## Videos after a sleep (status.md top, in 2.2.4)
- [ ] On the PC 2.2.4: a YouTube video at some minute, pause, other tab, right-click > sleep, back: same minute. Also with an ad first.

## YouTube's ads, closing a tab (status.md top, in 2.2.4)
- [ ] On the PC after 2.2.5: a few YouTube videos, one opened by middle click, one after another, Shorts: no ads, the video starts from 0 with sound and at normal speed.
- [ ] Open a link from a tab (also from the pinned YouTube), close it: you are back on that tab.

## Watching an agent (status.md top, in 2.2.3)
- [ ] On the PC, 2.2.3: give Claude a task with two or three pages, press Watch: the view goes along, the cursor is always there; pick a tab of your own: it leaves you alone.

## Drop a tab on another (status.md top, in 2.2.3)
- [ ] On the PC, 2.2.3: drag a tab onto another (a group), between two (only moves), back out (the group goes).

## Links from a pin, videos behind (status.md top, in 2.2.2)
- [ ] On the PC, 2.2.2: middle-click two videos in the pinned YouTube: one group below the pins, no sound; each starts when opened.

## Pins (status.md top; staying after a close is in 2.2.1)
- [ ] On the PC, 2.2.1: pin YouTube, play a video, Ctrl+W: sound stops, icon stays, a press opens YouTube.

## Tab groups from links (status.md, for 2.1.4)
- [ ] On the PC after the release: open a link in a new tab (page and link form a group), close one (the group goes), Ctrl+T from it.

## After 2.2.0 (released 2026-12-24)
- [x] The live home page's old backup download links: gone with the new home page (2026-12-30).
- [ ] Someone with a Mac or Linux on 2.2.0 sees the next version arrive by itself: the first real one.

## 2.2 on the PC, ask the owner first (status.md top)
- [ ] First start: everything there (snow switch, skins' name), new tab and Settings in the right light or dark.
- [ ] Settings > Passwords: the eye asks Windows Hello or the PIN once, Cancel shows nothing, the switch asks before it goes off.
- [ ] Extensions still there and working after the update; popup, options, off and on, remove.
- [ ] Memory with an empty Seek against 2.1.4 (the interface has its own profile now).

## Releases

## Legal (status.md top)
- [ ] Legal notice (Impressum) on the website: needs the owner's choice of name and address. Until then the only contact is GitHub.
- [ ] Free check of the name "Seek" on TMview (tmdn.org/tmview): couldn't be done from the cloud.
- [ ] On the PC after the next release: Settings > About > Open-source licences opens; the SmartScreen line in the welcome tour fits.

## Websites that broke in Seek (status.md top): on the PC with a test profile (SEEK_DATA_DIR), ask the owner first
None of these real sites was tried: they need accounts and the PC.
- [ ] YouTube; YouTube Studio: upload a video, go to another tab, it finishes. Google Docs and Drive (drag a file in), Gmail (attachment by dragging).
- [ ] WhatsApp Web and Discord: messages arrive in a tab behind; a call with another tab in front for 10 minutes.
- [ ] Trello (drag a card), Figma (Ctrl+wheel zooms the drawing), PayPal up to just before paying.
- [ ] Sign in with Google, Microsoft and Apple (popup closes itself, you're signed in). The router's page (192.168...).
- [ ] The sites that broke for the owner's friend: ask for names. If one breaks: "Website broken?" shows whether it's the ad blocker.

## Skins (status.md top, released in 2.1.2)
- [ ] On the PC, ask the owner first: put on Neon Night, restart Seek (still on), take it off (old look and picture back); with Glass
      on; Island and top layouts; share one (picture shows up in Downloads, form is filled in).
- [x] Edit mode's arrangement travels in skins (rules.json "arrange": a new part in arrange.js needs its name there too).
- [ ] Later: how often each was put on.

## Before the next release (security, memory, speed: on main, not released; the owner says when)
- [ ] The PC lists below (saved passwords first): only the owner's PC can show them.
- [ ] Release Linux and Mac again soon after: 2.0.x and 2.1.0 there can give a saved password to the wrong site (status.md top).
- [ ] New version number, then release.ps1 on the owner's PC (the signing key is only there).

## Less memory: measure and try on the PC (status.md top)
- [ ] bench\perf.ps1 with the old and the new seek.exe, 2 runs each: compare tabs10_after. Put the numbers in status.md.
- [ ] 6+ tabs on Normal: after ~5-6 min the oldest sleep, the last 3 don't. One with typed text, a call in the background,
      a running download: they stay.
- [ ] Try for the empty browser: perf.ps1 -ExtraArgs with --disable-features=...,SpareRendererForSitePerProcess (keep
      msWebOOUI,msPdfOOUI in the list). Only add it to browser_args if it clearly saves memory.

## Security check: try on the PC before releasing (status.md top)
- [ ] First start on a copy of the real data: every password and card still there, tabs back.
- [ ] Type `http://tauri.localhost/index.html` in the field: it searches, never opens. Settings, a second window, Island's dock
      and extension popups still work (they pass the new caller check).
- [ ] Saved password: fills on its own site; on a related address the key button has it; save, change and delete one.
- [ ] Pay page with a Stripe or PayPal box: the saved card goes in. A card on a normal shop page too.
- [ ] Google sign-in popup: opens, title starts with the site, closes itself, you're signed in.
- [ ] Agent: open_url `file:///C:/` is refused; `seek-mcp call wait 5` doesn't crash Seek; Ask with Gemini works and can't
      run commands; Stop ends the program (Task Manager).
- [ ] Sync between two folders: change and delete a password on one side; delete the sync file: bookmarks stay.
- [ ] Drop a link and a file on the column: nothing opens in Seek's place. Drag a tab out, then Esc: it stays.
- [ ] Private tab: zoom, download something, close: nothing in sites.json or downloads.json.

## Second check (status.md top, main, not released): on the PC, ask the owner first
- [ ] A video in full screen, then Ctrl+Tab: the other tab shows, with the sidebar.
- [ ] Download a file with a comma in its name: Open and Show in folder.
- [ ] Two programs downloading at once: Keep on one leaves the other waiting.

## Security: known, not fixed (bigger, or the owner's choice)
- [x] Extensions shared WebView2's profile with Seek's own interface: it has its own now (interface.rs, for 2.2).
- [x] Windows Hello or the PIN before showing a password or card (owner.rs, for 2.2). Not on Linux.
- [ ] An agent you Connect may use every site without asking (owner's choice); an agent's name is what it calls itself.
- [ ] A saved login is handed to its page on request, so a script running on that very site could read it (as in Chrome).
- [x] Extensions: Google's signature is checked and they update themselves (crx.rs, for 2.2).
- [ ] Marketplace: someone can edit their skin's form between the owner's look and the `approved` label. It is checked again and
      can only hold colours, words and a picture; look at the skin once more after it goes live.
- [ ] The public repo shows the PC's Windows user name (CLAUDE.md, bench/*.json, docs, tools/promo).

## Christmas and New Year look (status.md top)
- [x] The owner said yes; on main.
- [ ] The better hat and the Christmas switch (status.md top): release before 26 December.
- [ ] On the PC (ask first): the new tab with Glass and Liquid Glass on, a wallpaper, and the Island; memory with the new tab open.

## Edit mode (status.md top, main, not released): on the PC, ask the owner first
- [ ] With a page open: it gives way without a flash and comes back; pull the sidebar's edge, drop it on the other side; bar height.
- [ ] Moving the window by the sidebar's empty bits still works after parts were moved; close, minimise, maximise too.
- [ ] Restart Seek: the arrangement is still there. A second window follows. 125 % screen scaling.

## Settings in 9 pages (status.md, main, for 2.1.2)
- [x] The owner said yes to the pictures; merged into main.
- [ ] A look on Windows; website text "Settings > AI agents" when it is released.

## Linux and Mac (linux-mac.md)
- [x] Ubuntu 22.04: full screen crashed Seek. Fixed for 2.2 (status.md top).
- [x] The .rpm: installed and tried on Fedora 43 (2026-12-23).
- [ ] The .rpm updating itself was never tried (the .deb was). pkexec's real password window neither.
- [ ] Next release: publish `Seek_<version>_mac.app.tar.gz` with the .dmg, then `tools\mac-update.ps1 -Tag v<version>` on the PC, and see a Mac take it.
- [ ] Extensions on the Mac: their right-click items and keyboard shortcuts.
- [x] Mac: Ctrl+Tab while a page is full screen left a black screen, and closing that tab then crashes Seek (3 of 3; 2.1.2 too).
      2.1.3 passes everything else, 3 of 3 (Intel Mac), so it was released. Fix in 2.1.4 (status.md).
- [x] Released with 2.0.0 (Linux, Mac beta).
- [ ] Import a file that Safari itself exported (only made-up ones tried so far).
- [ ] Someone with a Mac tries it by hand: passwords, permissions, full-screen video, several windows, default browser.
- [ ] Someone with a real Linux desktop: Wayland, default browser, keyring, full-screen video, screen scaling.
- [ ] Measure memory on both.
- [x] Mac: the warning at the first start. No paid account (owner); `site/mac.sh` installs without it (linux-mac.md, "Trust").
- [x] Mac: "Save password?" with a link as the sign-in button: fixed in 2.3.0 (signin.py 4 of 4 on both Macs).
- [ ] Mac, by hand: a router's page (Local Network question), Command+1 on a French keyboard, a Zoom link, an update from one release to the next
      without a Keychain question.

## Liquid Glass (status.md, main, released in 2.1.0)
- [x] BitBoxBusiness added an MIT licence to his repo (2026-12-23), noted in ui/liquid-glass/README.md.
- [x] BitBoxBusiness is now called Joschy186 on GitHub (his old profile link is a 404). README.md changed at his request (2026-12-23).
- [x] The website and the app name and link Joschy186 (2026-12-23). His licence text keeps the old name: it is his to change.
- [x] His MIT notice is in ui/liquid-glass/LICENSE, so it travels with the code.
- [x] 2.1.2 glass tried twice on the PC (status.md).
- [x] Updated to Joschy's main of 2026-12-27 (36a3d4d): same code, English comments (2026-12-28).
- [ ] On the PC (ask first): Glass shade Bright and Deep over a dark and a white page.
- [ ] When PR 1 of Joschy's repo is in its main: copy it, and try `data-lg-mirror` on Linux and the Mac, where the glass can't bend today.
- [ ] After the next build: no brightness flicker when Ctrl+T opens over a dark page in the light theme; scaling above 100 %; a
      downloads card with files in it; on battery.

## Nothing of Edge in the way (2026-12-29): on the PC, ask the owner first
- [ ] Print something on paper: one page, two copies, both sides, black and white. A PDF's print (engine's window).
- [ ] A link to an app that is there (Zoom, Spotify), "always", then Settings > Permissions takes it back.
- [ ] A screen at 125 or 150 %: the picture behind a website's message is sharp and in place.
- [ ] Right click in Ctrl+K, in Settings, in a pop-up window.

## Less Edge (main, released in 2.1.0): still to look at on the PC (ask the owner first)
- [x] Seek starts at all (every webview shares the scroll bar setting), Settings window, a popup, Island.
- [ ] The AI window.
- [x] Right click on: text, a link, a picture, a text box (paste), inside a frame, a PDF (engine's menu), a page at 150 %. Ask AI.
- [ ] The menu at 125 % screen scaling.
- [ ] No "Kennwörter importieren" in text boxes.
- [x] Link address on hover. A misspelled address, then Try again, back, a good address. The certificate warning still shows.
- [ ] Ctrl+F in Google Docs. The error card in split view; Wi-Fi off and on.

## Profiles in the same window (status.md top, released in 2.1.0): on the PC, ask the owner first
- [ ] Switch back and forth: no flicker, also at full size and on a second screen; the taskbar shows one Seek.
- [ ] Music in one profile, switch: it plays on. New profile from Settings. "New window". Delete one that's in the background.

## Right-click items (status.md top, main, released in 2.1.0)
- [ ] On the PC: select text, right-click, "Ask AI about selected text" sits under Copy; the card shows the text and takes typing
      at once; also in a text box, a frame, a split and a second window; not in a private tab or password box.
- [x] The Mac has Seek's items in its right-click menu (for 2.2).

## Saving passwords (status.md top, released in 2.1.0)
- [ ] After the next release: a site where the card never came (ask the owner which), sign in, the card shows.
- [ ] Passwords on http home addresses (router, NAS): only if the owner wants it. Logins would need the port too (one address, many apps).
- [ ] On the PC: sign in with a wrong password, then the right one, click Save: the card goes and Settings › Passwords has the
      right one. Also with "show password" on.

## After 2.0.0
- [ ] After the next release: look at the new About page on the PC; its tiles and the four buttons at the bottom open their pages.
- [ ] Settings > About Seek > Buy us a coffee opens ko-fi.com/realdoy in a tab, also from the separate Settings window.
- [ ] Phone preview from Ctrl+K (status.md top, not released): with a side column the list of sizes stays; pick one, then Desktop view.
- [ ] Music stays awake (status.md top): Spotify in the back for 20+ minutes over several songs: never stops. Paused: it sleeps after 15 min.
- [ ] Owner checks: Claude signed in and its microphone question, a profile picture from a file, a screen scaled above 100 %.
- [x] F11 for the whole window (status.md top).
- [ ] F11 on the PC (ask the owner first): two screens, scaling above 100 %, Island, a maximised window comes back maximised.
- [ ] F11 on a Mac: never tried by hand (macOS may use F11 itself for "Show Desktop").
- [x] Linux: a popup that closes itself stayed as an empty window; a tab opened only for a download; the dock's middle click (for 2.2).
- [ ] VirusTotal (status.md top): on the PC right-click a link, a finished download and a program waiting for "Keep".
- [x] Mac: "Check link with VirusTotal" in the page's right-click menu (for 2.2).

## Permissions: what to look at on the PC (most of it passed in the 2.0.0 tests)
- [ ] Camera + microphone on one page: two cards, both work. Always allow, restart Seek: no card.
- [ ] Allow once: asks again after a reload. For this session: asks again after a restart. X: asks again next time.
- [ ] Settings > Permissions: change Allow to Block, reload the page: blocked. Reset all: everything asks.
- [ ] An answer saved by 1.9.1 still works, and can now be taken back.
- [ ] Second Seek profile, and a space with separate logins: ask on their own.
- [ ] Private tab: no "Always" buttons; close it, open another: asks again; nothing in permissions.json.
- [ ] Notifications: Always allow, restart, Notification.permission is "granted" before asking.
- [ ] Claude (already connected) works without a new card; block one site for it: it's refused there.
- [ ] Add an extension: the list of what it can do, then it installs.

## Now
- [ ] Claude's own window (status.md top, branch claude/project-thread-ju1gil): build on the PC when Numa gives a time,
      then: Ctrl+J opens it signed in; again = focus, minimized = restored, never two; close, reopen (same chat);
      restart Seek; size and place kept, second monitor, monitor unplugged, maximized; a space with separate logins and
      a second profile; a link in a chat -> Seek tab; Google sign-in popup; upload, download; microphone (Windows dialog
      over the chat; Always allow sticks after a restart and is in Settings › Permissions); small window,
      side panel (all layouts, full-screen video, minimize, two Seek windows), always on top; the title bar's menu;
      closing Seek closes it (no process left); memory with bench/measure.ps1. Then merge to main.
- [ ] Click outside to close (status.md top, on main, so part of any new build): on the PC build
      and check: page gets the keyboard after closing Settings; no flash when the page returns after the fade;
      Settings › Appearance colour picker and a drop-down, then click beside them (Settings should stay); Island:
      the dock's settings button toggles, a dock tab closes Settings; a full-screen video then Ctrl+,; Ctrl+K ›
      Settings (no blank picture behind). Then release.
- [ ] Speed work (search in Rust) is on main since 2026-12-23. No speed tests on the PC: the owner said no.
      New panels should use SeekLayers (dismiss.js).
- [ ] Customisation overhaul (status.md, on main, IN 2.0.0 at the owner's word; pull main before building,
      an earlier build doesn't have it). On the PC build and check before release.ps1: first start looks as
      before; each layout; theme By time (title bar, glass, pages flip too); toolbar hide-and-peek in Top, Side+bar
      and Slim bar (does the bar stay until the pointer leaves it? moving fast into the page may leave it out);
      tab preview in the top bar (page swaps to its picture: flicker?); dock at the top; drag toolbar buttons;
      glass + see-through; bench/measure.ps1.
- [x] Promo videos: STOPPED by the owner on 28 Dec 2026 ("just stop"). Don't make, plan or post any unless they ask.
      Unposted ones are private on YouTube, the Saturday task is off. Tools stay in `tools/promo/`.
- [ ] Profiles redesign (status.md top, main, not released): build on the PC and
      check: existing profile looks unchanged; pick a photo (file dialog, and drag one onto the editor in the panel
      and in the Settings window); two profiles open, edit one from the other then click its window (name, picture,
      theme, colour, wallpaper follow); sign-ins stay separate; pictures in every layout; drag to reorder;
      bench/measure.ps1. Then release.
- [ ] Profile button fix (status.md top): on the PC look at it in Slim bar and compact, open/close its menu in every
      layout. In Island: menu sits above the dock over a real page, and clicking the dock's face again closes it
      (depends on WebView2 focus, only reasoned about, not tried). Then release.
- [ ] New tab -> Start page (status.md, main, not released): on the PC build, then Ctrl+T on a page
      and type at once (does the first letter arrive? keyboard focus is the untested part); Ctrl+T twice; open a site
      from it (same row); Ctrl+W; switch spaces; split; a second window; restart. Then release.
- [ ] Now playing order (status.md top, main, not released): on the PC play YouTube
      in one tab and Spotify in another, switch tabs, check the card follows. Also a video embedded in an article.
- [ ] Profiles (status.md, RELEASED in 1.9.1 on the owner's word, not yet hands-on tested): test now; build on the PC, then: existing tabs/logins still there; make a profile, sign in
      to a site in both; close and reopen both; click a link in another app (opens in the last used); try deleting an open one,
      then a closed one; measure RAM with two open (bench/measure.ps1). Then snow, blizzard, the peeking animals. Then release.
- [ ] Rebrand (released in 1.9.0): once Seek updated itself, check the taskbar/Start/desktop icon, then retake
      site/shots with the new column logo. Shortcuts and Now playing tests below are now in 1.9.0 too.
- [ ] Now playing redo (status.md top, main, not released): on the PC play Spotify, check cover, bar, drag to
      seek, soft skip (volume comes back!), then Connect Spotify with the owner's own Client ID (♥, Up next).
- [ ] Shortcuts you can change (status.md top, main, not released): in real Seek change Ctrl+K to something
      else, press it on a page and in the column; give a key to Alt+something and F9; Reset all. Then release.
- [ ] Downloads redo (status.md top): in real Seek download an .exe (e.g. a Seek installer) and an unsigned one:
      does it stall at 100% and does Check open WebView2's box with Keep? Card in side/top/island layouts, the
      window (Ctrl+Shift+J), Open folder, Try again, the fly animation.
- [ ] Your AI / Ctrl+K Ask / routines (status.md top, main, not released): on the PC with Claude Code installed and
      signed in: Ctrl+K "ask open wikipedia and tell me today's featured article" (card, answer, Stop); Save as
      routine, run it from Ctrl+K; an upload routine (file picker card); welcome step; chat-site choice + Ctrl+J.
      Check whether `claude` is on PATH for Seek (the Claude desktop app's own Claude Code may not be).
- [ ] AI agents round (status.md top, main, not released): on the PC, build, then with Claude Code / the Claude app:
      ask_user card (buttons, text box, X, Show me, Stop during a wait), user_view with a selection, press_key
      Escape on YouTube Studio's upload dialog (also with the tab in the background), Connect Claude Code/Codex
      and check the allow rule / approval line got written. Then release.
- [ ] Middle-click closes a space (status.md, main, not released): try it in real Seek, then release.
- [ ] upload_file (status.md): release with the next version. Try TikTok Studio too. YouTube's dialog X didn't
      close on an agent click (tooltip only): look at why. Owner: delete the private draft "test sync" in YouTube Studio if unwanted.
- [ ] "Hide things for good" (released in 1.6.0): not yet tried in real Seek (needs real keys/clicks; the owner
      was at the PC during the 1.6.0 test). Try several hides in one round, Up/Down, Shift+click, undo, page menu
      list, Settings › Sites.
- [ ] Opera import (released in 1.6.0): the owner HAS Opera and Opera GX (%APPDATA%\Opera Software). Not yet run
      in Seek: import into a test profile, check bookmark/password counts (and Chrome's "locked" count).
- [x] Search region (1.6.0): tested on the PC, "apple" -> google.com/search?...&hl=de&gl=lu, German results with
      "Apple (Luxembourg)"; apple.com offers the Luxembourg store. Settings › Browsing › Region is there.
- [x] Agent cursor (1.6.0): tested on the PC via the control API: orange "Claude Code · typing" cursor + card.
- [ ] New welcome tour (main, not released): open it in real Seek (Ctrl+K › Welcome tour), import from Opera there,
      try the new "Bring your AI along" step (connect the Claude app, Get it links), then release. Fixed: it no longer says "Seek 1.0".
- [ ] Saved passwords fix (status.md, top): tested on the real PC in a throwaway profile (simple form, frame,
      popup, two-step, Save card); release with the next version. One unexplained crash of the test copy after
      closing a popup (not reproduced in 3 tries; popup timer now stops when the popup closes).
- [ ] Ego Lite plan, next (owner wants all of it, for any agent): 1.6 Chrome cookie import (Chrome encrypts cookies:
      DPAPI + app-bound encryption in new Chrome, check what's possible) and "ask an agent" from Ctrl+K (run an installed
      agent CLI such as `claude -p` / `codex exec` with Seek's MCP); 1.7 a `seek` command + skill for terminal agents;
      then saved routines. Plan: https://claude.ai/artifact/XR2LVdWg1rFf5xuNrqkSvZ
- [ ] 1.5: agent card in the Island layout not checked (the column card is); first click on the card after the window
      comes forward sometimes does nothing.
- [ ] Ship the "Get the Seek plugin for Claude?" card (on main, not released): check it on the real PC
      (open Claude with Ctrl+J in a fresh profile), then release.ps1.
- [ ] Owner's hands-on check of 1.4.1: sync on two PCs, real checkout with a saved card, Claude plugin in a
      chat. Checklist link in status.md. Fix whatever fails, then record results in status.md.
- [ ] PDF notes/highlights: WebView2's PDF viewer has no ink or highlighter (checked 1.4); would need a pdf.js-based viewer (big). Not built.
- [ ] Island: spaces are dots inside the dock, Now playing is a small pill in the dock (not separate floating pieces).
- [ ] Sync: tested with a temp folder on one PC (merge, deletions, encryption, wrong passphrase); not yet between two real PCs.
- [ ] 1.2 follow-ups: hover preview only in the side column (in tabs-on-top mode the page would cover the card);
      Bitwarden's in-page autofill still not seen with a real login; extension popups get the page you were on
      through a chrome.tabs.query shim (tab id -1 if WebView2 lists no match), so messaging that tab may fail.
- [ ] Seek.mcpb (Claude Desktop extension) is built by tools\pack-mcpb.ps1 and attached to each release; not yet
      installed in the owner's Claude app (they have the config-file registration already, confirmed working 2026-12-12).
- [ ] Goal 'under 100 MB at rest' isn't met: empty Seek is ~205 MB (GPU ~97 MB, WebView2 browser ~33 MB, UI
      renderer ~30 MB, helpers ~23 MB, seek.exe ~16 MB). Most of it is WebView2's own processes.
- [ ] Website: use the 1.1 screenshots in assets/shots/ (light/dark × side, top, command-bar, split,
      settings, welcome; made by bench/shots.ps1 with demo tabs, no personal data).
- [ ] Owner's PC: RBXIDLE (idle-mining app) helper scripts get stuck and burn 3–4 cores while idle;
      asked the owner whether to disable its 3 scheduled tasks (idlr, netidlr, netstartup). Untouched.
- [ ] Owner's PC: a Windows Firewall prompt for Brave (from the benchmark runs) may still be open;
      it's a Windows security prompt, left for the owner (Cancel is fine).
- [x] Benchmark done (ffb90a0): 3 runs, Seek/Chrome/Brave/Firefox. Re-run: bench\compare.ps1.
- [ ] Spotify / Apple Music web: Widevine and PlayReady are available in this WebView2
      (requestMediaKeySystemAccess says yes), the Spotify web player loads; playing needs an account,
      not verified. Windows media-session pause of desktop apps compiles and runs, not seen with Spotify.
- [x] Website is live at https://realdoy.github.io/seek/ (Pages source = GitHub Actions) and shows bench/results.json.
- [x] Google: Search Console verified, sitemap submitted (status "couldn't fetch" on 2026-12-22, look again in a few days).
- [x] Home page realdoy.github.io is live (home/). Look in a few weeks if Google shows "Seek Browser" and the icon.
- [ ] Idea: Microsoft Store (free for individuals; as MSIX Microsoft signs it, so no certificate). Needs packaging work.
- [ ] GitHub repo About: description, website https://seek.lu/seek/, topics (see status.md Website).
- [ ] Website: welcome picture (shots/light-welcome.webp) still says "Welcome to Seek 1.0"; retake on the PC.
- [ ] Installer isn't Authenticode-signed, so SmartScreen warns on first run (the site explains "More info › Run anyway").
- [ ] Add repo secrets TAURI_SIGNING_PRIVATE_KEY (contents of %USERPROFILE%\.seek-keys\seek-updater.key
      on the owner's PC) and TAURI_SIGNING_PRIVATE_KEY_PASSWORD (password.txt there) so the
      GitHub Actions release workflow can build releases. Setting secrets from the Claude session
      was blocked by its permission check; until then releases are made with release.ps1 on the PC.
- [ ] Owner to click "Set default" on Windows' Default apps page for Seek.
- [ ] Owner to confirm the Claude plugin in a normal chat of the Claude desktop app (on the 1.4.1 checklist,
      see status.md; list_tabs already answered through the Claude app on 2026-12-12).
      The Store build of Claude reads %LOCALAPPDATA%\Claude-Data\claude_pzs8sxrjxfjjc\
      claude_desktop_config.json (backup: claude_desktop_config.json.before-seek.bak).

## How to ship a build on the owner's PC
1. Bump `version` in src-tauri/tauri.conf.json and Cargo.toml.
2. `powershell -ExecutionPolicy Bypass -File release.ps1` at the repo root: builds seek-mcp, the signed
   NSIS installer and latest.json, and publishes the GitHub Release (installed Seeks update from it
   within a day, or at once via Settings › About › Check for updates). `-NoPublish` only builds.
3. To install on the PC right away: `install.ps1` (runs the installer silently via WMI, outside the
   Claude app's container; Seek lives in %LOCALAPPDATA%\Seek).
Changing only icon files doesn't make cargo rebuild: touch build.rs.

## Done 2026-11-29 (0.2.0 – 0.3.0)
- [x] Auto-update: tauri-plugin-updater (native-tls), check 25 s after start + daily, background
      download, "Restart to update" card, Settings › About. Tested: installed 0.2.0 found 0.2.1,
      installed it and restarted itself; default-browser registration kept (installer hook).
- [x] Real installer (NSIS, per-user, %LOCALAPPDATA%\Seek) with seek-mcp.exe as a resource and
      hooks that register/unregister the browser. Seek re-registers itself if moved.
- [x] Downloads: DownloadStarting handled (WebView2 bubble hidden), Settings › Downloads page
      (progress, open, show in folder, cancel, remove, clear), column indicator with progress
      ring, toasts, "Ask where to save" (Windows' Save dialog), Ctrl+Shift+J. Tested with a zip.
- [x] Site permissions: PermissionRequested → card in the column (Allow / Block, remember),
      stored per site in sites.json, editable in Settings › Sites; red camera icon in the field
      after camera/mic is allowed (WebView2 has no "in use" event). Tested with geolocation.
- [x] Chrome extensions: browser_extensions_enabled on every webview; add by Web Store link/ID
      (CRX from Google's update server, prodversion fallback 146/140/131, unpacked with Windows
      tar), list/enable/remove in Settings › Extensions, popup/options in a small window, puzzle
      button in the column. Tested: uBlock Origin Lite installs and blocks/neuters ad scripts;
      Bitwarden installs and its popup works.
- [x] Default browser, Settings window, Claude plugin, passwords, cards, tiles: see history.md.

## Known issues
- Freezing (TrySuspend) saves little memory (~6 %); real savings come from sleep (webview closed): 10 tabs
  1.84 GB -> 1.05 GB with 9 asleep. GPU memory doesn't grow over time (427 -> 424 MB in 6 min); it's mostly
  set by the heaviest visible page.
- Closing the main window closes every Seek window (session keeps them).
- Tauri injects `__TAURI_INTERNALS__` into web pages too. Capabilities do NOT limit Seek's own commands: Tauri refuses
  other origins, and `own_webview` in main.rs refuses other webviews.
- Spaces share cookies.
- Multi-webview is Tauri-unstable: watch Tauri updates.
- `SEEK_DEBUG_BLOCK=1` makes Seek log every request and the blocker's decision to stderr.
