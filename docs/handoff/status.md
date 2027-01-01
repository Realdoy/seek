# Status

## 2.6.1 (released 2027-01-01 for Windows, Linux and the Mac beta, from 1b15c23)
Owner, asked whether to release the Mac extension fixes: "release now." Text: docs/release-notes-2.6.1.md. Only Mac code changed since 2.6.0.

## Mac: extensions on macOS 26 (2026-12-31, in 2.6.1)
Owner: "pls finish everything!!!" (the open macOS 26 failures). Both in `macext.rs`:
- Ad blockers: on macOS 26, reading a finished rule list waits until WebKit has made the ones it is making, and uBlock's is made twice. Measured on GitHub's
  Macs: new tabs had no rules for 27 to 38 s more, only right after adding it (after a restart at once). That wait is WebKit's and stays. Fixed: when rules
  change later, new tabs keep the old ones until the new are read. The test now waits for the rules (up to 150 s), then checks as strictly as before.
- Found on the way, on macOS 15 too: an extension that lists its tabs (`tabs.query`) while one is on a site it may not read made WebKit ask, and Seek
  showed "... wants to use more"; until you answered, the extension stood still. Now, as in Chrome: no access and no question (`more_pages`). What an
  extension asks for itself (`permissions.request`) still gets the question.
Tested: mac-update.yml, run 53029100462: all passed on macOS 26 (first time since 2026-12-23) and 15; on Intel too (its
second try; on the first the machine lost its internet). "A site with a wrong certificate" failed once on 26 (run 52981934394, -1005) and passed since.

## 2.6.0 (released 2026-12-31 for Windows, Linux and the Mac beta, from 90209d3)
Owner, asked whether to bring the extensions page, tab volume and Discord status out for everyone: "JAAA". Text: docs/release-notes-2.6.0.md.
2.5.1 had Windows files only, so the Mac's install command (site/mac.sh) said "there is no Mac version in the list": a release needs publish-desktop.json and
tools/mac-update.ps1 too, every time.

## Discord Rich Presence (2026-12-31, in 2.6.0)
Owner: "Add native Discord Rich Presence to Seek Browser itself" (they were trying the PreMiD extension with Chess.com).
- Settings > Privacy > Discord, **off until turned on**. `src-tauri/src/discord.rs` talks to the Discord app over its local pipe (`discord-ipc-0` to `9`); no login, no
  new crate. While it's off no thread runs; on, it looks every 5 s and only sends changes.
- What it shows: "Browsing the web", or the name of a site in the `SITES` list, or (a second switch, off) the title of a video or game on the listed paths of those sites.
  Never: private tabs, agents' tabs, addresses, sites not in the list. To add a site, add it to `SITES`; think about what its titles say.
- The app "Seek Browser" is in the owner's Discord developer portal; its public ID is `APP_ID`. Its name there is what Discord shows. It is not the "Seek" bot.
- The settings aren't synced to other PCs. The privacy page has a line about it.
- Tested: `cargo test` (with a stand-in for Discord), tools/ui-tests/settings.js, tools/smoke/discord.py on Linux, the Windows run on GitHub (its taskbar check failed once
  at pressing a pinned icon and passed on a second try). On the owner's PC a test copy (2026-12-31): the real Discord accepted "Seek Browser / Chess.com" and took it away
  when Seek closed; Seek's own process stayed at 22 MB. Nobody has looked at the Discord profile itself yet.

## Site in the homepage style (2026-12-31)
- The seek.lu homepage is the main design language for every page. site/ no longer uses green: "The six" is night blue, the strip under the first picture is dark brown, and the privacy page is a white panel.
- The header on seek.lu is seek-nav.js from realdoy.github.io. It reads --frame and --on, and data-frame on sections.

## Each tab's own volume (2026-12-31, in 2.6.0)
Owner: "also let me change volumes of diffrent tabs!"
- Where: a slider in a tab's right-click menu; right-click or mouse wheel on the tab's speaker; the speaker in Now playing. 0 % is muted, unmuting goes back to the volume before.
  A click on the tab's speaker still mutes. Kept per tab through its next pages, sleep and a restart; a new tab starts at 100 %.
- How: WebView2 and WebKit only know "muted", so `scripts/volume.js` turns down the page's videos and sounds and its Web Audio, in every frame. The page goes on seeing its own
  volume (YouTube would remember the lower one for all tabs). At 100 % nothing of the page is replaced, because bot checks look for that; only once a tab is turned down.
- Limit: sound a page had already wired up with Web Audio (some games) follows for the sounds that start after the change; a long loop only after a reload. No louder than 100 %.
- Tests: tools/ui-tests/volume.js (the interface, and the script in Chromium), tools/smoke/volume.py (real Seek on GitHub's Windows machine).
  Passed there, on Linux and both Macs too (their own checks, not the volume one). Not tried on the PC. The sites check failed once on slow timers (1 tick in 3 s instead of 3) and passed when repeated.

## Corrected privacy page, legal notice waiting (2026-12-31)
- site/privacy.html rewritten in English and German. The old page said "no accounts", "no statistics", "hosted by GitHub" and "Stripe's page". Checked against the code and the
  live site: there are accounts, daily totals without IP or cookie at check.seek.lu, seek.lu comes from the owner's server through Cloudflare, and the card form is embedded.
- The owner turned off seek.lu's visitor log on 2026-12-31. If the web server is set up again, keep it off or change the page.
- Owner: customer emails and backups are deleted after 1 year. Nothing does that by itself yet.
- The legal notice (seek.lu/legal/, draft: realdoy.github.io PR 7) waits for the business details. When it is live, link it from the privacy page and the footers here
  (index.html with tools/de.json, skins.html with skins.js) and add the address to "Who is responsible".
- host.seek.lu needs its own change (private code): its privacy lines matched to this page, and the legal notice link.
- The home page's web address check (code in realdoy.github.io, tools/address-check/) has its own line there: the typed name goes to the registries and is not logged.
- If collection changes (a new counter, new cookies, other retention times), change site/privacy.html too.
Tested: the page in Chromium at 1280 and 380 px, tools/make_de.py.

## Mac check "a tab opened behind plays nothing until you look at it" (2026-12-30)
Failed on the Apple-chip job for 2.5.1 (run 52797897618), as once for 2.2.5. The test was wrong, not Seek: the tab stayed silent behind, but afterwards no
sound started in time, not even all of them in a normal tab in front.
- Cause: the build machine's own sound (macOS's `coreaudiod`) hanging for a while. Holding it up for 25 s on GitHub's Macs with the same 2.5.1 app made
  the old check fail the same way 8 of 8 times; without that the app passed on Intel and Apple chips. That it hung by itself in the failed run is
  concluded from this, not seen in its log.
- Now the check first waits until sound plays in a tab in front (else silence behind proves nothing), and gives sounds up to 60 s instead of 10 or 6.
  It still fails if a sound plays behind, or never starts once you look.
- With the same hold-up the new check passed 11 of 12 times. In the other (Apple chip) no sound came back within two minutes, on that page or its
  next one, so a hang can still fail the check, only much less often. Not looked into: whether WebKit or Seek could bring the sound back.

## Extensions page: easy to reach, developer mode (2026-12-31, in 2.6.0)
Owner: "i cannot open the extension page", "add a dev mode" (picture: PreMiD had opened `edge://extensions/?id=...`, a dead page of WebView2's).
- `chrome://extensions` and the like (`own_page` in omnibox.rs) never become a tab: Seek's own page comes up, from an extension's link (`tabs.create`,
  `tabs.update`, its popup) as well as typed. With `?id=` it shows that extension, unfolded.
- Settings > Extensions opens on **Installed**; the puzzle's menu always has "Manage extensions".
- **Developer mode** (Windows, `extDev`): load one from a folder, Reload, its ID, its folder. A folder of the owner's is used where it is: never changed, never deleted
  (`in_seeks_folder`), so it doesn't get extwindows.js either.
- **User scripts** (`chrome.userScripts`, what PreMiD wants developer mode for): WebView2 158 doesn't give them to any extension. Tried on GitHub's Windows machine:
  --disable-features=RestrictDeveloperModeAPIs and UserScriptUserExtensionToggle (each, both), and developer_mode in the profile's settings. The page says so at such an extension.
Tests: tools/ui-tests/extensions.js, `developer()` in tools/smoke/extensions-windows.py, `cargo test`. Not tried: the folder box itself, the owner's PC.

## 2.5.1 release (2026-12-30)
Windows released from dd6fb34 and installed on the owner's PC. Verified the installer checksum against GitHub and the running browser version. The AI plugin, news, passwords and watch UI suites passed 118 checks. Linux and Mac build run 52797897618 was queued at Windows release time.
Claude and ChatGPT setup cards in regular tabs and the AI panel offer Claude Desktop and Codex respectively. Windows also links to Seek.mcpb. Each offer has its own opt-out. Run tools/ui-tests/ai-plugin.js to check the flows. Includes the password server and Bitwarden fixes below.

_Last updated: 2026-12-29 (Bitwarden's warning about pages, not released; 2.5.0 released for Windows, Linux and the Mac beta: extension store, nothing of Edge in the way; 2.4.0 released for Windows, Linux and the Mac beta: extensions made better, new About page, Glass shade; 2.3.1 released for Windows, Linux and the Mac beta: extension windows / Bitwarden at PayPal, Save card, Downloads button; 2.3.0 released for Windows, Linux and the Mac beta: everything below marked 2026-12-28; websites in the Windows taskbar, on main, not released; 2.2.6 released for Windows, Linux and the Mac beta: every update says what's new; 2.2.5 released for Windows, Linux and the Mac beta: YouTube's "Ad blockers are not allowed"; 2.2.4 released for Windows, Linux and the Mac beta: YouTube's ads, closing a tab goes back to where it was opened, videos go on where you were after a sleep; 2.2.3 released for Windows, Linux and the Mac beta: drop a tab on another for a group, Watch goes along with the agent; 2.2.2 released for Windows, Linux and the Mac beta: links from a pin form a group, videos behind wait, small number on pins; 2.2.1 released for Windows, Linux and the Mac beta: closed pins keep their icon; 2.2.0 released for Windows, Linux and the Mac beta: the open lists worked through; 2.1.4 released: tab groups for opened links; 2.1.3 released: broken websites, second security check; 2.1.2 released: holiday looks, skins, edit mode, 9-page Settings, clearer glass, security and memory work; 2.1.0 released for Windows, Linux and Mac beta; 2.0.2 released: music stays awake; 2.0.1 released for Windows, Linux and Mac beta; Linux and a Mac beta released on the 2.0.0 page, code on a branch, see linux-mac.md; 2.0.0 released on the owner's word: everything on main; before that: permissions rework on a branch, for 2.0.0; customisation overhaul on main, part of 2.0.0; profiles redesign on main, not released; 1.9.1 released and installed on the PC: profiles, snow, new easter eggs; 1.9.0 released: rebrand, shortcuts, Now playing, seek-mcp CLI; Shortcuts you can change (main, not released); 1.8.0 released: Codex 1.8.0 work + easter eggs + side/bar/Arc layouts + tab close fix + Ctrl+K finds tabs; Your AI + Ctrl+K Ask + saved routines; AI agents: fewer Allow prompts, ask cards, more apps; middle-click closes a space; welcome tour AI step; welcome tour redone; both on main, not released; 1.6.0 released and installed)_

## Paid hosting on host.seek.lu (2026-12-30)
Owner: people should host their own website, start the free trial themselves and get a free subdomain, "like vercel but paid", plus Minecraft servers.
- https://host.seek.lu/ is online: upload a zip or a public GitHub project, get name.seek.lu, the owner approves it on /admin, then 48 free hours. Files only, no PHP or Node.
  Paying is by hand ("Keep it online" emails the owner; "Paid, add a month"). Minecraft is an order form, the owner starts the server.
- Code is not in this repo: project files hosting-2026-12-30/code (README there has the decisions), copy of the stack on the PC in claude-phone\seek-hosting.
  Runs on the seek-server VM in ~/seek-hosting (.env holds the admin key). Cloudflare tunnel route `*.seek.lu` -> http://127.0.0.1:8090, below seek.lu and www.
- The privacy page has a paragraph about it.
- Owner: "i wanna have to approve it!!! before anyone publishes!" Every site and every new version waits for the owner. No auto-approve.
- Home page (realdoy.github.io PR #6, live 2026-12-30): opens with three choices the owner asked for: host my website, Minecraft server, build me a website.

## Save password: "Seek can't reach your server: io: Der angegebene Host ist unbekannt" (2026-12-30, not released)
Owner's picture: the card for dash.cloudflare.com, os error 11001. The owner's Vaultwarden is connected and new logins go there; Windows found no address for its name.
- Why the name wasn't found is on the PC's side, not seen: most likely Tailscale off, or an address that only works at home. The card never says which address.
- Seek's part: a name that isn't found comes from `ureq` as an Io error, not `HostNotFound`, so the raw Windows text was shown. Now it names the server and asks
  what to check (Tailscale, for a `.ts.net` name).
- New: if saving in the connected vault fails, the card also has "Save in Seek" (Seek's own list). Not for a login the vault already has: its old password would go on filling in.
  A login kept in Seek isn't moved to the vault later by itself.
- Tested: tools/ui-tests/passwords.js and vault.js, `cargo test` on Linux (a real failed lookup). Not tried: Windows, the owner's server.

## New look for all seek.lu pages (2026-12-30, live with this push)
Owner sent the finished files (seek-lu-files.zip) and chose "Publish them". Same look everywhere: full coloured pages, large type, a frame that takes the page's colour.
- This repo: site/index.html, app.js, style.css, two art files, tools/de.json, tools/make_de.py (mailto links stay whole on the German page).
  "Make it yours" is now the first page of the site. skins.html and privacy.html share style.css and take the look too.
- Also seek-phone (made by its tools/make_site.py), windotra (docs/) and realdoy.github.io (home page, one-dollar/).
- The home page now sells website making and hosting in Luxembourg first (from 49 EUR a month, four languages); the apps come below. Its title no longer says
  "Seek Browser" (it did for Google, see "Getting found on Google"); that name is still in the WebSite data and on /seek/.
- Its form sends by itself since 2026-12-30 (owner: "why do the people have to go to email"): the owner's own Google Apps Script (free, no ad; code in
  realdoy.github.io/tools/seek-mail.txt, address in `SENDER` in its index.html) emails support@seek.lu. Changing the code: paste it at script.google.com, then
  Deploy > Manage deployments > edit > New version (keeps the address). If it fails FormSubmit sends (activated), then a filled-in email is offered. WhatsApp button: put the number in
  `WHATSAPP` in realdoy.github.io/index.html and it appears. site/privacy.html names both.
- home/ here is the old home page: don't copy it over the live one.
- Tested in Chromium before the push, 1440 and 390 wide, every page: no errors, nothing too wide, no missing files. To go back: revert the commit in that repo.

## Bitwarden's "this page interferes" warning (2026-12-29, not released)
Owner: "this sucks", a picture of create.roblox.com's authenticator step with Bitwarden's German alert (its inline menu switched off) and Claude's cursor on the page.
- Cause: Seek. The agent's cursor and the link preview were popovers on the page itself. Bitwarden brings its menu to the front again each time a popover
  comes or opens, and after 7 times in 5 seconds it switches the menu off and alerts. Each step of Claude's in a dialog counted, and so did each link the pointer passed.
- Now the popover is inside their closed shadow root (`agent_cursor.js`, `linkpill.js`): still over the page's dialogs, but nothing Bitwarden counts. The cursor
  hangs on `<html>`, not `<body>`, where Bitwarden also wants to be last. **Anything new Seek draws on pages: never a popover on the page itself.** The right-click menu still is one (once per opening, far from 7).
- Tested: `tools/ui-tests/pwmenu.js`, 7 of 14 checks failed before, all pass now; the same with Bitwarden's own menu code (its
  `autofill-inline-menu-content.service.ts` from GitHub without types and imports, `BITWARDEN=<file>`; not kept here, it's GPL), which showed the same alert before.
  Not tried: Roblox itself, the whole extension with an account, the owner's PC.

## 2.5.0 (released 2026-12-29 for Windows, Linux and the Mac beta, from 3473629; owner chose the store and "no Edge" in one update)
Text: docs/release-notes-2.5.0.md. Tested: runs 52469984243 (Windows; the check "leaving a page with something typed in it" passed only on its second try, and failed again
in 52474847233. It was the test: its page was called "Leave" too, and just after F5 it clicked that tab instead of the button. Run 52476905318 pressed Stay and Leave 96 times on
four machines, half of them the moment the box was there: every first click worked) and 52469987262 (Linux, Mac). Not installed or opened by hand on the owner's PC.

## Seek's own extension store (2026-12-29, in 2.5.0)
Owner: "i want my own extension store". Free, on GitHub, like the skins. **Settings › Extensions** has two parts now: **Store** (`extstore`, ui/store.js) and
**Installed** (`extensions`, the page as it was). The puzzle's menu and Ctrl+K lead to the store; the three suggestions on the old page moved into it.
- What stands in it is the folder `extensions/` on main (`index.json`, written by `tools/extensions/shop.py index`); `src-tauri/src/shop.rs` reads it when you open the store.
- **Made by Seek** (4: Copy Anywhere, No Shorts, Site Notes, Video Speed): all their code is in `extensions/<name>/files/`. Seek takes a file only with the
  fingerprint (SHA-256) from the list. Their IDs start with `aaaaaaaa` (`is_ours`), so updates ask Seek's store, not Google.
- **From the Chrome Web Store** (19): only name, line and picture are here; the files come from Google with its signature, as before. Only uBlock Origin Lite,
  Bitwarden and Dark Reader were tried in Seek ("Tried in Seek"); of the others only that Google hands them out.
- Before adding, a question says what the extension may do. Suggestions: a GitHub form (issue "Extension: ..."), `.github/workflows/extensions.yml` answers with
  what it asks for; the owner's label **approved** puts it in, **removed** takes it out (extensions/README.md).
Tests: tools/extensions/test_shop.py, tools/extensions/try.js (the four in Chromium), tools/ui-tests/store.js, `cargo test shop`, `store()` in tools/smoke/extensions-windows.py. On GitHub's Windows machine
everything about the store passes; one other check failed that comes and goes on other branches too (the size of a window an extension opens itself).
Not tried: the owner's PC, the Mac, a real suggestion on GitHub, No Shorts on the real YouTube (only on a copy of its page's parts).

## 2.4.0 (released 2026-12-29 for Windows, Linux and the Mac beta, from 5a2dafa; owner: "release with extensions!")
Holds the extensions work below, the new About page and Glass shade. Text: docs/release-notes-2.4.0.md. Tested: runs 52439705858 (Windows, all jobs) and 52439705769
(Linux, Apple chip), all passed; 52439705792 only the three known ad blocker checks on macOS 26. Not installed or opened by hand on the owner's PC.

## Nothing of Edge in the way (2026-12-29, in 2.5.0)
Owner: "no edge vibe anymore!!!!!! MAKE EVERYTHING SEEK". What the engine still drew in Edge's look, now Seek's (Windows):
- **What websites ask** (boxes.rs, ui/boxes.js): alert, confirm, prompt, "Leave this page?", a server's sign-in, "open this app?" (with "always", kept in
  Permissions as `open:<scheme>`; `mailto:` opens at once after a click; a deny list of schemes, `NEVER`). A page in a background tab waits behind a card.
  From the second message on: "No more messages from this page". A page that waits can't be captured the usual way, so `boxes::picture` asks Windows (PrintWindow).
- **Print** (print.rs, ui/print.js): Ctrl+P, the menus; preview, pages, paper, colour, Save as PDF. "Windows' print window" stays reachable there.
- **Pages that don't open**: own cards for certificates, too many redirects, empty 4xx/5xx and invalid answers. For a certificate "Details" shows the engine's page, the
  only way on to such a site: nothing about safety changed. Errors the engine can't name stay its own, so a SmartScreen warning is never hidden.
- **Right click** in Seek's own fields and in pop-up windows (pagelook.rs `interface`, `window`). **Shift+Esc** opens Settings > Tabs and memory, not Edge's task manager.
- Every "Are you sure?" of Seek's own is `Seek.sure()` (never `confirm()`/`prompt()` in ui/). chrome:// and edge:// addresses open Seek's own pages.
**Still the engine's**: PDF reader, a website's own Print button (the page waits for `print()`), developer tools, screen-share chooser, form suggestions, message boxes in
pop-up windows and the AI window, SmartScreen's warning, the F7 question. The name websites see still has `Edg/` in it (changing it can break sites).
**Learned**: the engine only gives a page's questions away from the next page on, and `add_child` starts loading at once. So `add_page` makes the webview and tells it in one
go on the main thread. (Turning the first page away and asking again left blank tabs: don't.) An app that isn't installed is never reported: a link to it does nothing, as in Chrome.
Tested: tools/ui-tests/boxes.js; tools/smoke/boxes.py with real mouse and keys on GitHub's Windows machine, and all the older tests there. Not tried: the owner's PC, printing on paper,
an https site's "always open".

## Extensions made better (2026-12-29, for 2.4.0; owner: "release with extensions!")
Owner: "improve the extensions!" (after adding Bitwarden: hidden puzzle button, windows as tabs).
- **Popups as in Chrome** (Windows; `at_button` in extensions.rs): no title bar, at the button you pressed, as big as the page (scripts/extpopup.js measures it,
  Chrome's limit of 800 x 600), gone when you click elsewhere, press Esc or its button again, or when the page calls window.close() (that did nothing before).
  "Elsewhere" is asked of Windows every 0.1 s while a popup is open (`has_front`); a dialog of the popup's own doesn't count. Options open in a normal window.
- **The puzzle is always there** in the column (tabs on top: once you have an extension). Its menu shows each one's own picture; the pin beside it gives an
  extension a button of its own (`pinned` in extensions.json, so per profile). Pins stand above the foot of the column, or by the tools on top. Ctrl+K finds extensions too.
- **On a Chrome Web Store page** a card offers "Add to Seek" (`offerFromStore` in ui/extras.js: goes by the tab's address only). It opens Settings, which asks as always.
- **Settings › Extensions**: pictures, what each one says about itself, details folded away, "Check now" for updates (put in place at once on Windows), three suggestions.
- One the engine doesn't list (any more) used to vanish from Seek without a word. It stays now, as "It isn't running", with "Start it again" (`lost`, `repair`).
Tests: tools/ui-tests/extensions.js; `popups()` in tools/smoke/extensions-windows.py (GitHub's Windows machine, with Bitwarden, Dark Reader and uBlock Origin Lite). All pass. A window an extension
opens itself was 400 x 630, not the size asked, on two runs before that; extwindows.js now asks again a few times (until the extension gives it another size itself; that was undone at first). Found and fixed there:
Bitwarden's popup says no width of its own (380 then), and the extension's background part took the popup for the current tab, so Dark Reader couldn't be
turned off for a site (extwindows.js asks the popup over a BroadcastChannel; extensions helped by an older Seek get today's part at the next start).
Not tried: the owner's PC, a real Bitwarden account.

## Glass shade: Bright or Deep (2026-12-29, main, NOT released)
Owner asked twice for the newest glass, which looks the same; shown a clearer, less dark one: "let user choose!"
- Settings > Appearance > Glass > "Glass shade" (`liquidShade`, synced, not part of skins). **Bright** is the default, so everyone gets it with the
  update; **Deep** is the look up to 2.3.1.
- Bright (`airy` in ui/liquid.js): dark glass has less colour of its own (18 % menus, 26 % search; Deep 27 and 36) and dims only as far as white
  text needs. Over a dark page its colour is lighter (`--ground`), so it stands out instead of turning black. Brighter rim, 15 % more bend on
  menus and search, light glass a little clearer. About's Joschy card is light glass in both themes.
- The sample above the choices is a dark page in the dark theme, where the two differ most.
Tested: tools/ui-tests glass.js (contrast 4.7 or more in both shades), settings.js, holiday.js, skins.js; cargo check for Windows. Not seen on Windows.

## A nicer About page (2026-12-29, on main, not released)
Owner: "improve the about page". Settings > About Seek (`Seek.pages.about` in ui/extras.js, "Settings > About" in ui/custom.css):
- On top one card with the logo, the version, Check for updates and the automatic update switch (the version stood there twice before).
- What's new: a list over 300 px starts cut off, with "Show all".
- Website, support address (a click copies it), welcome tour and coffee are four tiles; then Joschy's glass card (its title used to touch the picture),
  "Built with" together with the licences, and new buttons for GitHub, Discord, YouTube and Instagram (`Seek.community`).
- Website and Joschy's card now close Settings over the page, as the coffee link did, so the opened tab isn't behind it.
Tested: tools/ui-tests news, glass, settings, layouts, strict, leaks; pictures in light, dark, without glass and 700 px wide. Not tried in real Seek on Windows.

## 2.3.1 (released 2026-12-29 for Windows, Linux and the Mac beta, from 57ac904; owner: "is it done? if yes release")
The three things below. Text: docs/release-notes-2.3.1.md. Tested: run 52422932675 (Windows, all jobs passed) and 52422935435 (Linux, Intel Mac and
Apple chip, all passed). Not opened by hand on the owner's PC.

## Bitwarden took over the PayPal sign-in (2026-12-29, released in 2.3.1)
Owner: "when i try to pay with paypal and click on einloggen inside of paypal i go to bitwarden, and i cannot do anything". PayPal asks for a passkey, Bitwarden
answers instead of Windows and opens a window of its own (`chrome.windows.create`). Four things were wrong with such windows, for every extension:
- They came as a tab in place of what you were doing. Now a small window in front (`is_extension_window` in browser.rs: goes by the address, WebView2 doesn't
  say if it was a window or a tab). The pop-up blocker leaves them alone.
- WebView2 opens the window but answers the extension with null, and Bitwarden's request died there. `scripts/extwindows.js` is put before an extension's
  background script when it is added or updated, and at the next start for those already there (`help_windows` / `renew` in extensions.rs); it finds the real window.
- WebView2 never says that the window closed (`chrome.windows.onRemoved`); the same script does. Closing Bitwarden's window then brings Windows' own passkey question.
- The place and size an extension asks for moved the page inside Seek's window, half out of sight. `stay_in_place` (webview2.rs) puts it back and sizes the window.
Tested: `tools/smoke/extensions-windows.py` ("an extension's own window"), and Bitwarden 2026.11 from the store on a made-up page like PayPal's, on GitHub's Windows machine.
Not tried: real PayPal, a real Bitwarden account, the owner's PC.

## Downloads button always there (2026-12-29, released in 2.3.1)
Owner: "downloads sollen immer angezeigt werden". Until now #dl hid itself unless something ran or was downloaded since Seek started.
- Always shown now, with nothing downloaded too (the card then says "Nothing downloaded yet"). Also new in Tabs on top (its own arrangement
  left it out; the address gives up a little room under 700 px) and in the Island's dock, where it opens the Downloads window.
- Whoever took Downloads out in Settings › Toolbar or edit mode keeps it out.
Tested: tools/ui-tests/downloads.js (every layout, narrow and wide, the dock) and the other interface tests around it. Not tried in real Seek on Windows.

## Save that seemed dead, and the missing puzzle button (2026-12-29, released in 2.3.1)
Owner, on 2.3.0, at their Vaultwarden's own page: "i cannot click save passwort", "how is it installed? how can i see?" (the Bitwarden extension).
- Seek's short messages (`toast`) were in the middle of the window, where the web page lies over them: a Save that failed said why, and nobody
  could see it. They are now beside the page (`placeToast` in app.js): in the column, or in the bar on top. Still behind it: Island, folded column.
- The card says "Saving…" (a password server may take up to 30 s), takes no second click meanwhile, and shows the reason itself if it fails.
- Why saving failed for the owner isn't known: it was never visible. Ask what the card says after the next release.
- Adding, removing or switching an extension in Settings (a window of its own) didn't tell the main window: the puzzle button came only after a restart.
Tested: tools/ui-tests/passwords.js and the other interface tests. The puzzle button's fix is only compiled, not tried on the PC.

## 2.3.0 (released 2026-12-28 for Windows, Linux and the Mac beta, from 71ba566)
Owner: "once everything finish push seek browser new version". Holds everything since 2.2.6: Vaultwarden, taskbar pins, closing and opening again,
"Save password?" on more sites, the Mac fixes, seek.lu and support@seek.lu in About, Joschy's newest Liquid Glass. Text: docs/release-notes-2.3.0.md.
Tested: runs 52385400269 (Linux, Intel Mac, Apple chip: signin.py 4 of 4 on both Macs now) and 52385400251 (Windows), all passed. mac-update.yml 52384989249: only the three
known ad blocker checks on macOS 26 fail; its macOS 15 Apple-chip job got cancelled. latest.json has all five entries, all files download. Not installed or opened by hand on the owner's PC.
After a release the website's download links follow by themselves once a day; to have them at once, start the "pages" workflow by hand.

## Getting found on Google (2026-12-28)
Owner: "make it so when i search for seek on google we are top one ... i want people to easily find us".
- Plain "seek" (SEEK jobs, the dictionary word) isn't realistic; the goal is "seek browser". In a US web search that day the github.io home page and
  the GitHub repo both came up for it, below an Android app and others; seek.lu didn't yet (submitted to Search Console the same day).
- The home page's title had lost the word "browser". Since realdoy.github.io PR #5 (live on seek.lu 2026-12-28) title, description and first line say "Seek Browser".
- The root .txt file named with 32 hex characters is the IndexNow key (Bing and others): keep it. All 8 sitemap addresses sent 2026-12-28, answer 202
  (received, key still being checked). Google doesn't use IndexNow.
- home/ here is older than the live realdoy.github.io page: change the live repo, don't copy home/ over it.
- Owner only: GitHub About > Website still says realdoy.github.io/seek. Ideas: Microsoft Store listing, AlternativeTo listing.

## Websites in the Windows taskbar (2026-12-28, released in 2.3.0)
Owner: "Man soll websites auch wenn man möchte in die windows taskbar als quick acces anpinnen können".
- "Pin to Windows taskbar" in a tab's right-click menu, the page menu and Ctrl+K. On a front page one click; further in it asks: the website or only this page.
  Not in private tabs, not on Linux or the Mac.
- `src/taskbar.rs`: a shortcut in Start menu > "Seek sites" (`seek.exe --profile <id> --site <address>`) with its own AppUserModelID and the site's best
  icon (`taskbar/<id>.ico` beside profiles.json; the interface turns any picture into PNGs, `taskbarIcons` in app.js).
- Windows only pins after asking you, and only for the program in front: a second small seek.exe (`--pin-site`) takes the site's name, shows a small window and
  calls TaskbarManager. Where Windows refuses ("Feature com.microsoft.windows.taskbar.pin is not available"), the window says how by hand:
  right-click its icon in the taskbar, "Pin to taskbar". Microsoft says the refusal is gone from Windows 11 build 26100.7705 / 26200.7705 on; Server 2025
  26100.34034 still refuses.
- A press on a pin goes to a tab that shows the site already, else opens one, in the profile it was pinned from. The pin stands for the shortcut only:
  the page opens in Seek's window. Unpin as usual in the taskbar; the Start menu entry stays until deleted or Seek is uninstalled.
- Started by a pin, Seek takes its own AppUserModelID back (`own_name`), else all of Seek would stand under the site's icon.
Tested: tools/ui-tests/taskbar.js; Rust tests and tools/smoke/taskbar.py on GitHub's Windows machine (shortcut, pinned by hand from its icon, pressed with Seek closed and open: all right).
Not seen: Windows' own question (Yes / No), real sites' icons in the taskbar, the uninstaller line.

## Closing Seek and opening it again (2026-12-28, released in 2.3.0)
Owner: "when i open and close the browser then open again, sometimes buggy". No details, so a test does just that and looks at the screen
(`tools/smoke/reopen.py`, Windows and Linux, also in windows.yml). Found and fixed:
- Opened again right after closing (about a quarter of a second): on Windows nothing opened at all. The closing Seek still took the new start for itself
  (single-instance) and then went away. Now it notes that it is closing (`closing.txt` in the profile's folder, `profiles::closing`); a new Seek waits until
  the old one is gone (its `profile.lock` free, at most 15 s), and a start that still reaches the closing one is started again.
- The window always came back at 1280 x 820. Now where it was, as big as it was, maximized if it was, the other windows too (`winplace.rs`, kept in
  session.json). If its screen is gone, Windows picks the place.
- The interface asks for its first state while last session's tabs come back; an answer from before them, arriving late, left an empty tab list
  until the next change (seen in the code, shown with tools/ui-tests/reopen.js; app.js and dock.js).
- Windows: at about 1 of 5 starts the window stayed empty for 5 seconds, also long after closing. Since 2.2.0 the interface has a WebView2 profile of its
  own, and WebView2 sometimes stands still when the first webview isn't on its default profile. An empty page on the pages' profile goes first now and is
  closed right after (`interface::go_first`). GitHub's Windows machines, not counting the first start ever: 35 of 156 starts slow before, 0 of 264 after.
  The first few starts in a brand-new folder can still have it. A bare WebView2 app: 0 of 30. An empty message every 20 ms made no difference.
Tested: Rust tests; UI tests (reopen, news, layouts, dragtabs, full, children); all of tools/smoke on Linux and GitHub's Windows machines. tools/smoke/profiles.py failed there now and then (main too): it
pressed keys before the engine had started for the first time; it waits for that now (16 of 16).
Not known: whether this is what the owner saw; nothing was run on the PC.

## "Save password?" on more sites (2026-12-28, released in 2.3.0)
Owner: "the passwort pop up isnt everywhere". No site was named, so sign-in pages of every common kind were tried in Chromium; nine sent nothing:
- The "button" is a link or a plain box (then the next page, a form sent by script, or a form that is only hidden); a button in
  another form than the password's; a text box shown as dots; a second, readable box for "show password".
- fill.js now notes such a press and tells Seek once the page is left (`beforeunload`) or the form goes, within 30 s. Not at the press: it could be
  "show password". A link to another page ("Forgot password?") doesn't count, nor do boxes for codes.
- Still no card, on purpose: Google/Apple sign-in and passkeys (no password there), a login already saved, "Never here" sites.
- Still no card, open: plain http pages (a router, a NAS, a home server), where Seek neither saves nor fills; a sign-in in a frame inside a frame.
Tested: tools/ui-tests/passwords.js (all nine failed before); tools/smoke/signin.py in a real Seek on GitHub's Windows and Linux machines. Not tried: the owner's PC, real sites.
Mac (Intel, passes): its WebKit has no `beforeunload` in Seek, so `pagehide` is listened to as well. Not run on an Apple chip.

## Your own Vaultwarden (2026-12-28, released in 2.3.0): see vaultwarden.md
Settings > Passwords connects to the owner's Vaultwarden: its logins fill in, new ones can be saved there. Tested against a real
Vaultwarden and a real Seek on Linux; not yet on Windows or with the owner's server.

## Mac: trust, and pages that stayed blank (2026-12-28, released in 2.3.0)
Owner: "mac sometimes not working well... mac doesnt trust seek". What goes wrong for them wasn't said, so this is what a look through the
Mac code and GitHub's Macs showed; the released 2.2.6 fails every one of the page checks in tools/smoke/mac.py.
- A page that can't load (dead link, wrong address, no internet, bad certificate) stayed blank, or the old page stayed. Now Seek's card with "Try again".
- Links for other apps (mail, phone, Zoom) did nothing. Now they open there; Seek asks first, except for mail and phone links you click.
- Sites that ask for a name and password (routers) couldn't be opened. Now there's a box for it.
- After every update macOS asked for the Mac's password as soon as Seek needed saved passwords. Now the old Seek hands the key to the new one.
- Command+1 to 9 on French keyboards. A clear text for macOS's "local network" question.
- `site/mac.sh`: installs Seek without macOS's warning (website, README). The warning on the .dmg can't be removed for free.
How, and what can't be had for free: linux-mac.md.
Tested on GitHub's Macs: macOS 15 (Apple chip and Intel) passes everything: tools/smoke/mac.py, update.py (the new version reads the key without a question; the first
item it can't, which is the question people got), mac.sh with 2.2.6; smoke.py on Intel. macOS 26: the same, except that the link for another app wasn't
seen there (GitHub had no free machine for the last run). Not tried: a router, a French keyboard, Zoom, a person's own Mac.

## seek.lu, and This-is-NOREAL (2026-12-28, released in 2.3.0)
Owner: "füge die webseite von seek in die about seek", "Joschy has a new username on github", "i bought seek.lu!"
- https://seek.lu/ is live. It is a copy of realdoy.github.io (seek.lu/seek/ = this site/, plus seek-phone, windotra, one-dollar), served by an nginx
  behind Cloudflare that is not in this repo: it refreshes itself and rewrites realdoy.github.io to seek.lu. Seen from outside only.
- So nothing is set in GitHub Pages. Don't enter seek.lu as its custom domain: GitHub would then send realdoy.github.io to seek.lu, where the copy
  is made from realdoy.github.io.
- Settings > About has "Website" (Seek.website in ui/extras.js); the README's website links go to seek.lu.
- Owner, later that day: "our new homepage is seek.lu! so change it everywhere!" So seek.lu is the main address: canonical, hreflang, share pictures,
  sitemaps, robots.txt, make_de.py's BASE, the privacy link in Settings, Seek Phone's site, the GitHub profile, discord.json's links. The github.io pages
  still work and tell Google that seek.lu is the real one. New pages: always write https://seek.lu/.
- Kept on github.io on purpose: WinDotra's store address (src/Studio.Store.cs), the Discord bot's CONFIG, old Discord posts, the name in the bot's skip list, and skins.page in discord.json (the bot knows its skin posts by that address: changing it posts them all again).
- support@seek.lu (iCloud mail): footers, privacy page (both languages), README, home page, Settings > About ("Copy address").
- Joschy186 is now https://github.com/This-is-NOREAL: README, website, About, Appearance, credits. The licence text is Joschy's and stays.
Tested: tools/ui-tests/glass.js, settings.js, news.js. Not seen on Windows.

## Joschy's newest Liquid Glass (2026-12-28, released in 2.3.0)
Owner: "use the new version of liquid glasss from joschy!"
- ui/liquid-glass/ is Joschy's main of 2026-12-27 (36a3d4d). That version only translates the comments to English: minified, old and new code are
  byte for byte the same, so nothing looks or runs differently in Seek.
- Joschy's really new work is not in that main yet: branch claude/project-thread-ihn0wx (PR 1), glass that bends in Safari 26.4+ and Firefox too, also
  fixed bars while scrolling (`data-lg-mirror="page"`). Chrome's engine keeps its old path, so on Windows it changes nothing. Not taken: unfinished.
Tested: tools/ui-tests glass.js, settings.js, holiday.js. Not run on Windows (same code).

## Seek is on Instagram (2026-12-25): https://www.instagram.com/seek_browser/
Owner: "edit everything! we also have a insta account now!!"
- Added beside YouTube: website and skins page footers, the structured data Google reads (`sameAs`), the privacy page's list of links
  (English and German), README, home/index.html.
- realdoy.github.io repo (live): "Join in" cards and one dollar page footer now have all socials (TikTok too), the Discord bot's link lists and an
  announcement post (discord.json). Not seen: the post in Discord itself.
- Not in the app: Seek itself links to none of its social pages.

## Every update says what's new (2026-12-24, released as 2.2.6)
Owner: "make it so it always says what the new update is!!!!!!"
- Before: the card only said "Seek X is ready", and nothing after the restart. The texts were only on GitHub.
- `docs/release-notes-<version>.md` is the one text for all of it. It is built into Seek (build.rs, src/news.rs), so it needs no internet and is the same on
  Windows, Linux and the Mac. Lines under a `**Windows**`, `**Mac**`, `**Linux**` or `**Mac and Linux**` heading only show on those.
- After an update: a card "New in Seek X" that stays until you close it, with the versions you skipped below. Column folded, Island or tabs on top: a line with
  "See what's new", which opens Settings > About. Closed once = closed in all windows and profiles (`news-seen.txt` beside profiles.json; not synced).
  Coming from a Seek without this: only the newest version's text. A fresh install: no card.
- Before it: the "is ready" card lists it too (latest.json "notes"; the version that is waiting only). Settings > About has it any time.
- It can't be forgotten: `cargo test` fails and release.ps1 stops when the version has no text. release.ps1 takes the text from that file (-Notes is gone).
Tested: Rust tests; tools/ui-tests/news.js; a real Seek on Linux (last read 2.2.2: the card with 2.2.4 and 2.2.3, OK, restart: gone). release.ps1's change was not run (no PowerShell here); GitHub's Windows, Linux and Intel Mac machines passed; the Apple-chip job passed too, shortly after the release (also the check about tabs opened behind that failed once for 2.2.5).
mac-update.yml on macOS 26: the three ad blocker checks right after adding one fail, as with 2.2.0 (run 51539351252); macOS 15 passes.

## Videos go on where you were after a sleep (2026-12-24, released as 2.2.4)
Owner: "when a window goes to sleep it doesnt remember the time i was on when i closed on the vid".
- Cause: a sleeping tab closes its page and kept only the address. YouTube's own memory doesn't always help (signed out, history off).
- `scripts/video.js` (every frame, so embedded players too) notes the time on pause, when the tab leaves the screen and every 5 s while playing;
  `media.js` passes it on; `Tab.video` keeps it (also in session.json, not for private tabs, and for Ctrl+Shift+T).
- The page that opens again gets it once (`__seekPlace`) and seeks to it, matched by the video's length: an ad before it is left alone, and a player
  that jumps back to 0 while it gets ready is put back for 10 s, unless you click or press a key.
- Not for live streams, loops, videos under 30 s, or the first 5 s. Whether it plays or waits is up to the site, as before.
Tested: tools/smoke/video.py in a real Seek on Linux and on GitHub's Windows machine: plain, in a frame, after an ad, after a restart; the version before fails all four.
YouTube itself wasn't tried (it asks build machines to sign in).

## Closing a tab goes back to the one it was opened from (2026-12-24, released as 2.2.4)
Owner: "wenn ich zb nen neuen link öffne und der ist ganz unten, und ich mache den link zu, möchte ich dass es wieder zurück zu dem tab geht".
- Before: the neighbour below took its place, so a link at the bottom ended on some other tab. Only pages that closed themselves went back.
- `Tab.back` (the page a link came from, or the tab you were on for Ctrl+T and the like), used in `Browser::take_away`. If that tab was closed
  before, the one it came from itself. A pin you closed isn't opened again; one that only sleeps wakes up.
- In a split the other half still stays; the page in another space or window, or after a restart: the neighbour, as before.
Tested: Rust tests (`closing_a_link_goes_back_to_its_page`) on Linux. Not tried on Windows.

## YouTube's video ads (2026-12-24, released as 2.2.4, redone in 2.2.5)
Owner: "why am i looking at youtube ads right now!??? add blocker not working??"
- Why: the blocker only stopped requests and hid boxes (shield.rs). YouTube's video ads come from YouTube's own servers, listed in the same answer
  as the video, so no version of Seek ever blocked them on purpose.
- 2.2.4 changed JSON.parse and Response.json for the whole page, jumped ads to their end and pressed "Skip". The same evening the owner got YouTube's
  "Werbeblocker sind auf YouTube nicht erlaubt". See the next lines for what 2.2.5 does instead.
- `scripts/ytads.js`, in front of doc.js in `doc_script`, only acts on YouTube's sites: takes adPlacements, adSlots, playerAds and ad Shorts out of
  ytInitialPlayerResponse and of what `fetch` brings, only if the answer's own address (native `response.url`) is /youtubei/v1/player, get_watch or
  reel_watch_sequence. JSON.parse, Response.json and Response.text stay YouTube's own.
- An ad that starts all the same runs silent at 2x, nothing more.
- What YouTube checks, every 5 s (names change with each of its versions): a made-up answer with ads through JSON.parse, `new Response().json()` and
  `fetch()` of a data: address posing as /youtubei/v1/player must keep its ads; the page's scripts are searched for code that removes ads; hidden bait
  boxes; a made-up "Skip" button pressed at once; bait requests. In the player: an ad over in less than 40% of its time, or a "Skip" press that isn't
  a real one. One failed check brings the message. Its text is in every answer: leave it there, YouTube checks that too.
- Follows the ad blocker switch and "off for this site", from the next page on. Nothing on the page is touched when it's off.
- In a tab opened from a link (Windows) the script can come after the first page's own scripts: then an ad can show, silent and fast.
- Own code; uBlock's rules for YouTube (GPL) only told what the answers hold. YouTube changes this often: when ads are back, compare with
  uBlock's quick-fixes.txt. Not handled: waits YouTube adds before a video.
Tested: tools/ui-tests/ytads.js; and with the real YouTube page in Chromium (2026-12-24): ads put into its answers by hand were gone on the first and the
next video, and YouTube's own checks found nothing (with 2.2.4 they did), also with Seek's request blocking and hiding on. No video plays on build
machines (sign-in), so not seen with real ads or a signed-in account.
2.2.5's build: Windows, Linux and mac-intel passed. The Apple-chip job failed "a tab opened behind plays nothing until you look at it" once (even the tab in
front played only part of its sounds, and it passed on Intel); GitHub had no free machine to repeat it. Released on the owner's yes, knowing that.

## Watch: you go along with the agent, its cursor always there (2026-12-24, released as 2.2.3)
Owner: "when i click watch - the ai - it shows also when its switching the tab and alway the mouse cursor too".
- Before: Watch only showed the tab of that moment, and the cursor came for clicks, typing and scrolling and faded after 8 s.
- `FOLLOW` (control.rs): from Watch on, each step of that agent in another tab brings that tab to the front (`follow`). It ends when you
  pick another tab yourself, press Stop or Take over, or the agent does nothing for 2 minutes. An open menu or Ctrl+K isn't closed for it.
- Before the page changes, the agent's cursor flies to the tab in the column or bar and presses it ("agent-goes", extras.js; 0.56 s per change).
  Not to be seen with Island or a folded column: there the page just changes.
- On the page the cursor stays while you watch, also for reading, waiting and thinking, with what the agent does beside it (`rest_cursor`);
  after a new page loads it is back in the same place (`page_loaded`). It is above the page's own dialogs (popover) and never on the agent's screenshots.
- "Show the agent's cursor" off: Watch still goes along, without a cursor.
Tested: Rust tests; tools/ui-tests/watch.js; the smoke test "Watch: you go along..." in a real Seek on Linux, by hand (in smoke.py it runs on Windows only). Windows: passed on GitHub's machine, run 51653127504.

## Drop a tab on another: a group (2026-12-24, released as 2.2.3: "when linux and mac are out pls push/publish")
Owner: tabs dragged onto each other and let go should become a group.
- `dropAt` (app.js) says what a drop does: the middle 44% of a tab groups (`group_onto`; the tab lights up), its edges and the gaps between
  tabs move the dragged one there (a line shows where, now also after a tab). Dropped on a grouped tab: joins that group. Within one group it only moves.
  Also with the tabs on top and with icon tabs. Before, the whole tab meant "put it before this one", and letting go on itself moved it to the end.
- The group is called "Group 1", "Group 2"... and goes away once one tab is left (`Group.auto`), unless you named or coloured it.
- With the tabs on top, a tab dragged out of a group now really leaves it (it kept the group before).
Tested: Rust tests, tools/ui-tests/dragtabs.js (real mouse in Chromium, three layouts), the other tests of the interface it touches, and a real Seek on Linux
(third tab onto the first: "Group 1"; dragged out again: gone). Windows: built and all its tests passed on GitHub's machine, but the dragging itself wasn't tried there.

## Links from a pin form a group, videos behind wait (2026-12-24, released as 2.2.2: owner chose "Ja, 2.2.2 veröffentlichen")
Owner: middle clicks in the pinned YouTube tab opened tabs outside any group, and every video started playing at once.
- `Browser::pin_group` (browser.rs): links from a pin share a group named after the site, below the pins; the pin stays a pin. `Group.from_pin`:
  it is there from the first link and goes with its last tab. After a restart it is found again by its name.
- `Tab.quiet`: a tab opened in the background (link, Ctrl+click...) is muted and `scripts/hold.js` pauses whatever starts, also in frames.
  Looking at it (`select_now` -> `webview2::let_play`) starts it from the beginning, with sound. The page still loads at once.
- Why it played: such a tab loads just off screen, so for the page it is visible. On Windows Seek's scripts reach the first page of a link tab only
  when it is read in (`first_page_scripts`); until then the mute keeps it silent, and what already ran goes back to its start.
- Not covered: a sound that is in no page element (`new Audio()`) or WebAudio isn't paused, only silent until you look.
Tested: Rust tests; smoke.py "a tab opened behind plays nothing until you look at it" in a real Seek on Linux and on GitHub's Windows machine (run 51561066008, all Windows tests pass) and Macs; a pin with two link tabs on Linux.
YouTube itself couldn't be tried: it asks build machines to sign in.

## The number on a pin (2026-12-24, released as 2.2.2)
Owner's picture: "456" covered the pinned YouTube icon. Now a small badge in the corner, "9+" above nine; the whole number is in the
hint. Pins as rows: at the end of the row. Seen in Chromium in the four pin looks.

## Closing a pinned tab keeps its icon (2026-12-24, released as 2.2.1 for Windows, Linux and the Mac beta: "done ig release!!!", "also release thge mac an dlinux version")
Owner: a pinned YouTube left nothing at the top once closed. Closing removed the tab, pinned or not.
- `Browser::take_away`: a pin's page closes (its memory is given back), the icon stays, back on the page that was pinned (`Tab::home`, saved
  in session.json; pins from before take the page they're on). What it showed last comes back with Ctrl+Shift+T.
- A closed pin never opens by itself when another tab closes or you change space. A private pin closes completely.
- Right-click on a pin: "Close, keep the icon" (Ctrl+W) and "Unpin and close". Dragging a pin out or "Unpin" works as before.
- Tried in a real Seek on Linux (close, restart, open again); the Windows code is only checked by the compiler.

## For 2.2: everything on the "known, not fixed" lists that could be fixed (released as 2.2.0 on 2026-12-24, on the owner's yes)
Owner: "for the 2.2 DO EVERYTHING make it so everything works", and F11 goes out with it. Nothing here was tried on the owner's PC.
**Passwords and extensions**
- `owner.rs`: before a password or a whole card shows (Settings > Passwords, Cards: eye, copy, edit) Windows Hello or the PIN asks, on the
  Mac Touch ID or its password. A yes counts for 5 minutes. Switch "Ask if it's you" (`askOwner`, on); turning it off asks too. Filling in on
  sites doesn't ask. No PIN set up: shown as before, and Settings says how to get one. Linux has no such question. Test copies skip it
  (`SEEK_TEST_OWNER=1` to have it).
- `interface.rs`: Seek's own windows have a WebView2 profile of their own ("seek-interface-1"), so an extension that may read every site can't
  reach them. The few things kept in localStorage move over once (a hidden window, "ext-old-things"). Extensions are managed through an awake page of the
  usual profile, or an unseen window made for that moment (`host` in extensions.rs). `SEEK_ONE_PROFILE=1` in a test copy: the old way.
- `crx.rs`: a downloaded extension must carry the Web Store's own signature (as Chrome checks), for the ID that was asked.
- Extensions update themselves: looked up once a day with "Update Seek by itself" on. A version that wants nothing new is put in place at the
  next start (same folder: the engine knows an extension by it), on Windows 2 seconds after it by adding it again (`renew`): swapped before the
  start, WebView2 went on with the old background part; one that wants more waits for a yes in Settings > Extensions.
**Linux**
- Full screen on Ubuntu 22.04 crashed Seek. The cause is Ubuntu's WebKit, built with GCC 11, which frees an object twice in
  `co_await` code; every WebKitGTK app there has it. On such systems (`full_screen_breaks`: glibc older than 2.38) Seek does full screen
  itself (`scripts/fullscreen.js`). `SEEK_OWN_FULLSCREEN=1` in a test copy tries that anywhere.
- Seek updates itself: the .deb or .rpm after your password (`install_package` in updater.rs). Needs entries in latest.json: `tools/mac-update.ps1`.
- Music from other apps in Now playing, pausing them and starting them again (`mpris.rs`; test: tools/smoke/player.py).
- Fedora 43: .rpm installed and all of tools/smoke passed for the first time. Page pictures failed there (JPEG with a see-through part): fixed.
**Linux and Mac**
- Frames of other sites: AI agents read and click in them, and saved cards go into payment companies' boxes (`scripts/frame.js`).
- A tab or popup whose page closes itself goes. On Linux an empty window stayed.
**Mac**: "Ask AI" and "Check link with VirusTotal" in the page's right-click menu (`watch_menus`); websites see Safari's name (`agent`), some
said "unsupported browser". Self-update and extensions: linux-mac.md.
**Windows, a real bug since 2.1.3**: a link that opens a new tab only to download a file: WebView2 asks for the empty tab to be closed, Seek did, and
that stopped the download. It waits now (`download_window`). WebView2 says nothing more about such a download, so Seek watches the file itself
(`unseen_state`): size unknown = done after 20 s without growth, 5 minutes without growth = failed. Its own empty "Downloads" box is shut at once.
Unseen windows of Seek's take no focus (`focused(false)`), or an open menu closes.
**Everywhere**: a tab opened only for a download goes by itself; middle click on a space in the dock asks in Seek's own way; Joschy186's
new name in the app (his licence text stays word for word, with the old one).
**Tested**: Rust tests, all UI tests, tools/smoke on Ubuntu 22.04 and 24.04 and Fedora 43, an old .deb updating itself to a newer one.
GitHub's Windows machines (87236d7): websites, smoke, profiles, sleeping tabs, extensions: all pass, now each on a machine of its own
(windows.yml), so the old "stands still after 10 minutes" trouble doesn't get in the way. The interface's own profile costs 1 to 4 MB (one
against two profiles, 4 times each: +4.4 and +0.9 MB). Macs: updates and extensions pass on macOS 15 (Apple chip and Intel). On macOS 26 the test's
blocking rules came too late: WebKit makes all lists in one queue (its source, safari-7624), so at Seek's very first start an extension's
wait behind Seek's own; the test waits for them now (c5e7bcf). Passes on macOS 26 too (run 51455499739), but not on a slow one (run 51496200146:
the list was made 23 s after the start and new tabs still didn't have it a few seconds later, behind uBlock's); after a second start it blocked at once.
Also macOS 26: `place` (browser.rs) gave a full-screen page its small place back inside WebKit's full-screen window, and closing it 3 s later
though it was still full screen most likely crashed Seek. Now `away` (wkwebview.rs) leaves it alone until it's back, and closing waits up to 20 s. Passes on macOS 26 and 15 (run 51455495587), also closing the tab 0, 0.3 and 1 s after full screen starts. The Mac's right-click items were seen in
pictures; the very first menu after a start missed them (fixed in d1a964e). 22.04's F11 check failed once when two test runs shared the machine.
**Never tried**: the real Windows Hello and Touch ID questions, Keep on a program from a new tab, a real card in a real payment box, the .rpm update.

## Mac: updates by itself and Chrome extensions (2026-12-23, NOT released, linux-mac.md)
Owner: "also mac cannot find the new updates", "on mac you cannot use chrome" (asked: extensions). How: linux-mac.md; the first Mac update
needs `tools/mac-update.ps1` on the PC after the release. Tested on GitHub's Macs (macOS 15 and 26) with debug builds: an old Seek updated
itself, came back in front with its tab; extensions added from the Web Store: uBlock Origin Lite and Dark Reader work, Bitwarden opens on
macOS 26 and says "WebAssembly is not supported" on 15. Not tried: Settings > Extensions by hand on a Mac, signing in to Bitwarden,
a Mac update to a real release. Found on the way: `guard` (wkwebview.rs) took away extensions' blocking rules at every page; and WebKit itself (seen on macOS 15 and 26.7) never gives those rules to tabs opened later, so Seek does (macext.rs, `give_rules`; tested by tools/smoke/extensions.py). GitHub is short of Apple-chip Macs, so mac-update.yml also runs on an Intel one.

## main is protected (2026-12-23)
Owner: "Yes, protect both". Rule "Owner checks changes": others open a pull request and Realdoy approves it (`.github/CODEOWNERS`);
nobody else can push to, force-push or delete main. Realdoy can still push directly. The skin marketplace
(skins.yml) writes `skins/` to main with its own deploy key: secret `SKINS_DEPLOY_KEY` in the environment `skins`, which works
only from main. `gh workflow run skins.yml` tries whether that key still works.

## F11: full screen from anywhere (2026-12-23, released in 2.2.0)
Owner: "make it so F11 is fullscreen in anything!"
- `toggle_full` in browser.rs, for any of Seek's windows: a Seek window, Settings, the AI window, popups, extensions' windows. In a Seek
  window the page gets the whole screen; pointing at the left (or top) edge brings the column and the bar out. Island: the dock and
  the window buttons hide too. The side panel of the AI chat stays. F11 again, or the maximise button, goes back.
- It works whatever is open (command bar, dialogs, edit mode): one listener at the top of app.js; pages through keys.rs like other
  shortcuts, so it can be changed in Settings > Shortcuts. Also in Ctrl+K ("Full screen"). Someone's own F11 shortcut keeps winning.
- `FULL` (F11) is apart from `Browser::fullscreen` (a page's own, a video): a video that ends leaves F11 on; F11 during a video ends both.
- Switching profile in the same window leaves full screen first. The window isn't full screen again after a restart.
- Windows: Tauri itself ends full screen when a video does, so `page_fullscreen` says it again when F11 is on.
- Tests: tools/ui-tests/full.js, and real key presses in tools/smoke/smoke.py (Windows and Linux; not the Mac).

## README with pictures (2026-12-23)
Owner: "improve the README maybe add images". Rewritten: banner, download table, real screenshots (light or dark follows the reader's GitHub
theme), measured memory table; build steps and code map are folded under "For developers". Pictures: `site/shots/` (shared with the website:
renaming one there breaks the README) and `assets/readme/`. Corrected: it still said "No extensions" and the old split view key.

## 2.1.4 (2026-12-23): tab groups for opened links, on the owner's word ("make this in in a seperate updadte!", "if everything done publish everyhing"), released for Windows, Linux and the Mac (beta)
Text: docs/release-notes-2.1.4.md. Also in it, Mac only: `leave_fullscreen` (wkwebview.rs). WebKit gives a full-screen page a screen of its own;
hiding or closing the page there left it black, or crashed Seek. Now `select` and `close` (browser.rs) first bring it back, then go on.
Tested: Windows green on 7a9ea94; profile switching 97 of 97 on three machines (12 s twice, both about 11 minutes after the machine started);
Linux .deb all good on Ubuntu 24.04, 22.04 still has the full-screen crash; Mac full screen 6 of 6, Intel and Apple chip.

## 2.1.3 (2026-12-23): released for Windows, Linux and the Mac (beta), on the owner's word ("When both pass", then "if everything done publish everyhing")
Everything on main; the sections below down to 2.1.2 that say "not released" are in it. Tab groups for opened links come after, on their own.
Text: docs/release-notes-2.1.3.md. Also in it: a profile that is slow to start leaves the old one on screen for up to 12 s (was 5 s, then
an empty see-through window). The "profiles" test failing on GitHub was those machines standing still 7 to 10 minutes after they start:
40 rounds on four of them, with and without backdrop.rs, failed twice each, all in the same minute.

## Second security and bug check, of 2.1.2 (2026-12-23, main, NOT released)
Owner: "check the Security! and bugs". Read again: skins (app, website, GitHub check), edit mode, profiles, downloads, agents, passwords,
sync, import, updates, page scripts. No way found for a website or a skin to run code in Seek or reach passwords, files or settings.
Fixed, each with a test unless it says otherwise:
- Another tab picked while a page is full screen (video, then Ctrl+Tab): the new tab stayed hidden. Full screen now ends first
  (`end_fullscreen` in browser.rs; seen failing and then working in the real app on Linux, tools/smoke/smoke.py). Also when a full-screen page crashes (no test).
- Windows, in 2.1.0 and 2.1.2: clicking a download link put "Can't reach this site" over the page you were on (WebView2 says the
  same error for a link that becomes a download as for a site that refuses; `Lost` in pagelook.rs now also asks for an error page). And a tab picked again while that
  card showed stayed white on its next page until you left it and came back (`select` in browser.rs: woken after it was hidden).
  Found and tested with tools/smoke/smoke.py on GitHub's Windows machine.
- Skins: what you arranged or resized while wearing one was lost when you changed or took off the skin. Now it stays (`with_yours`
  in skins.rs): a layout setting that is neither the old value nor the skin's is yours. Colours still go back.
- Skins: one named "Before picture" overwrote the saved new tab picture (same file name).
- Skins: a full disk is said, not ignored; without the saved old look a skin doesn't go on.
- Edit mode: a slider let go where it started blocked all dragging until you left edit mode (`range` in customise.js).
- A made-up arrangement could squeeze the address field to nothing. It now keeps 80 px in the sidebar, 110 in the bar.
- Windows: files with a comma in the name didn't open or show in Explorer (`explorer` in commands.rs, no test: Windows only).
- Windows: "Keep this file?" for a renamed program could be tied to another program downloading at the same time (`renamed` in downloads.rs).
- Spotify sign-in: any page could end the wait by calling the sign-in address; wrong answers are now passed over (no test).
Left as they are: todo.md "Security: known, not fixed".

## Links opened in a new tab form a group (2026-12-23, released in 2.1.4)
Owner: "when you are on website 1 and open a link on there and it opens a new window, it should automatically create a group for it",
"in a separate update", so it was kept out of 2.1.3.
- `Browser::add_link_tab` (browser.rs) places every tab a page opens and makes the group, named after the site. Later links join it.
  Popups (sign-in, sized windows) and VirusTotal's page don't make one. Links from a pin: see the top (2026-12-24).
- `Group.auto`: Seek's own group goes away when one tab is left. Renaming or colouring it makes it yours, then it stays.
  A new tab of your own (Ctrl+T) opened from such a page goes below the group, not into it (into a group you made it still does).
- Settings > General > Tabs: "Group tabs opened from links" (groupLinkTabs, on by default). Also in Ctrl+K, and synced.
- Fixed on the way: a tab taken out of a group could end up in the middle of it, which showed the group twice. A group of private tabs
  is no longer written to session.json.
- The website fixes are merged in; `add_link_tab` takes the place of their `add_beside`.
Tested: Rust tests, ui-tests, all Windows tests at GitHub (sites.py has a check for it). Not on the owner's PC.
profiles.py failed there twice, 9 to 10 minutes after the machine started, and passed on a rerun of the same commit: the machine stalls then.

## Websites that broke in Seek (main, 2026-12-23, NOT released, after 2.1.2)
From a friend's list the owner forwarded (13 points; which sites broke for them wasn't filled in). Each was first reproduced on
GitHub's Windows machine with tools/test-pages/sites and tools/smoke/sites.py: the old code failed 16 of 18 checks there.
- Drag and drop inside pages works (Tauri's file-drop catcher swallowed it): tabs, popups, AI chat, extension windows.
- New windows are the page's own (`SetNewWindow`, webview2.rs `new_windows`, browser.rs `window_asked`): window.opener, empty windows
  filled later, forms sent into a new tab, blob PDFs, window.close, links inside popups. `add_beside` places every tab a page opens.
  WebView2 doesn't run start scripts on such a window's first page: `first_page_scripts` puts them in.
- Pop-up blocker: a window without a click stays shut, with a card "Open it / Always allow" (permission kind "popups").
- Zoom: Ctrl+wheel, Ctrl+plus/minus/0, pinching, in tabs, popups and the AI chat; kept per site.
- A page that hangs gets a card (Wait / Reload) that goes by itself. Only a page whose process ended counts as crashed.
- Tabs behind: TrySuspend's answer counts now. No sleep with typed text, a page that objects to closing (only if you used it), a call
  (connected WebRTC, asked over DevTools; or camera/microphone allowed on that page). Neither frozen nor asleep: downloads, uploads
  over 256 KB, sites whose notifications you allowed. All others sleep as before.
- Address field: home and test addresses (192.168..., localhost, .local, .test) over http, one http try when https is refused, file
  names are searched, mailto: and tel: go to Windows.
- Strict sites (Trusted Types, style-src): picker, password list, reading mode, dark pages, hidden things and ad hiding work
  (scripts/style.js: a <style>, or an adopted sheet where that isn't allowed). Readability.js has two small changes, marked.
- Ad blocker: frames are "subdocument" and count as their own site; uBlock's and Brave's "unbreak" lists, their exceptions only
  (fetched like EasyList; +0.1 MB). `shield-lists.txt` says which lists shield.dat was made of.
- "Website broken?" in the page menu (trouble.rs): loads again without the ad blocker, remembered for the site, and copies a
  diagnosis: hosts, counts and scrubbed script errors only.
- Passwords in sign-in fields inside open Shadow DOM: filled and saved (fill.js `all`). Accept-Language ends with "en".
- On the first page of a tab another page opened, WebView2 loses the scripts' messages: firstpage.js and `listen_first_page` carry them.
Tested on GitHub's Windows machine (run for 9a3cbe0, all green): sites.py, smoke.py, profiles.py, sleep.py, Rust tests; interface tests in
Chromium incl. new strict.js, broken.js and Shadow DOM in passwords.js. Memory with six heavy tabs: 690 MB, 497 MB after three minutes (main
before: 699 and 501). The address field and "Website broken?" have no run on Windows of their own (Rust and interface tests only).
Not tested: the owner's PC, and every real site that needs an account (list in todo.md). Linux and the Mac: compiled on Linux, not run.

## Column no longer goes dark when another app is in use (main, 2026-12-23, NOT released, after 2.1.2)
Owner: "sometimes the side bar is being darkened and when i click on it again it is lighter again". With Glass (see-through window)
on, Windows turns Acrylic/Mica into a flat colour behind any window that isn't in use. backdrop.rs tells the frame it is still in
use (WM_NCACTIVATE); focus events in Seek are unchanged.
- Tried on the owner's PC (6bcb073, frosted, dark), brightness of the column: 71 in use, 59 after clicking away without it; 71 all
  the time with it, 3 rounds. Mica, light theme, two windows, minimise, maximise fine; Seek still notices losing focus.
- Changed after it, NOT seen on Windows: glass turned on while another window is in front (Seek's own Settings window) left the
  column dark until a click; the frame is now told once at that moment too.

## Legal gaps closed (2026-12-23): website live with the push, app part on main, NOT released
Owner asked "could someone sue us?" and said yes to fixing what needs no name or address. They won't pay for anything (no lawyer, no trademark).
- Microsoft's WebView2 licence asks for a notice to users while SmartScreen is on: in the welcome tour (last choices), Settings > Privacy
  ("What leaves your computer") and site/privacy.html. Keep all three as long as SmartScreen is on. "Nothing is sent anywhere" was untrue: don't write it again.
- ui/licences.txt: licence texts of everything built in, shown under Settings > About, also in Seek.mcpb. Run `python tools/make_licences.py`
  after any change to Cargo.lock; desktop.yml warns when it's out of date. About 47 KB zipped.
- Website: fonts from site/fonts (no Google), privacy page in English and German, softer claims (ad blocking, open source, test version,
  engine size), "aren't connected to Seek" in the footer. The row "No usage data sent by default" is gone: it wasn't true of the engine.
- Tested: ui-tests (settings, welcome, skins, guards, children, leaks) and the website in Chromium. Not seen on Windows.

## Santa hat and a Christmas switch (2026-12-23, main, NOT released, after 2.1.2)
Owner: "fix the hat lol", "make the christmas theme toggable!!!" (the setting was too hidden).
- The hat is redrawn and sits on top of the logo instead of over the arrow. Over a picture the line under the clock is white.
- A "Christmas" (later "New Year") switch in the new tab's corner all season. The same in the right-click menu of the sidebar, bar and
  new tab, in Ctrl+K ("christmas"), and first in Settings > Appearance in season. festive.js `Seek.holiday`. Off also stops the snow.
Tested: tools/ui-tests in Chromium. Not on the owner's PC.

## 2.1.2 (2026-12-23): released for Windows, Linux and the Mac (beta), on the owner's word ("yes publish right now")
Everything on main. The sections below down to 2.0.2 that say "not released" are in it or in 2.1.0. There is no 2.1.1.
Text: docs/release-notes-2.1.2.md.
Tested at GitHub: Linux all; Windows all but "a real website" (Wikipedia's 429). Not installed on the owner's PC by hand.
Claude Code on the PC asks the owner to allow `gh release create`: the request shows in the thread and the Claude app.

## Security, memory and speed work on main (2026-12-23, NOT released; goes out with the next version, when the owner says so)
Owner: "add those". Two branches joined with 2.1.0: claude/exciting-meitner-bqqynb (sections "Branch joined with main", "Less memory"
and "Security and bug check" below) and claude/project-thread-shed7g (speed).
- Decided while joining: a "Save password?" card takes a click at once (only permission cards wait half a second, counted from when
  they come on screen); saving a password tries again while another program holds the file, and the offer stays if it fails.
- Speed, kept: typing in Ctrl+K and the address field no longer copies the whole history; tab search is ranked in Rust
  (`find_tabs`); an interface that already shows a state isn't sent it again (`changed` in browser.rs).
- Speed, changed: the branch sent tab changes 12 ms later from a thread of their own. An older state could then land last and stay on
  screen, and the interface could get a command's answer before the change it made. Now sent at once, one at a time.
- Measured on Linux, release build, 20,000 history entries, same results: suggestions 13 -> 12 ms per key ("g": 26 -> 19), tab
  search's history part 4.0 -> 1.2 ms. A small gain, not one you'd notice on a fast PC.
- `SEEK_BROWSER_ARGS` (bench/flags.ps1) only works in a test copy (SEEK_DATA_DIR).
- Tested: 82 Rust tests, all interface tests, tools/smoke/smoke.py and steal.py with the real Linux app. On GitHub's Windows machine: tools/smoke/smoke.py,
  profiles.py and sleep.py and 76 Rust tests. Six heavy tabs there, on "Sooner": 690 MB, 495 MB after three minutes. Linux passed too.
- Not tried: the owner's PC (they said no to speed tests there). The list is in todo.md.

## Christmas and New Year look (2026-12-23, main, NOT released; owner said yes to the pictures)
Owner: "make the browser more christmas themed, and also new years themed when the time has come".
- ui/holiday.js decides by date: Christmas 1-26 December, New Year 27 December - 3 January. Setting `holiday` (auto, christmas,
  newyear, off) and `holidayColors`, in Settings > Appearance > Holidays. It sits on top of your look (look.js: accent) and
  writes nothing, so your own look is back after. A skin (`skin` not empty) or a gradient of your own keeps its colours.
- Christmas: string of lights above the column's buttons (or on the top bar), snow on the address field, red and green frame; new tab
  with garland, Santa hat, forest, a tree (click: lights off/on), days until Christmas, now and then a sleigh; snow.js as before.
- New Year: gold lights, midnight frame; new tab with night sky, a Luxembourg-like town, party hat, countdown (in seconds for the last
  hour), fireworks (click the sky for one; 30 seconds of them at midnight). Your own new tab picture stays, only without trees or town.
- Cost: small repeating SVGs (ui/holiday/, drawn by tools/make_holiday.py, 40 KB). Lights rest after 12 s unless the new tab shows; the
  fireworks canvas draws only while something flies, nothing after a minute without moving. On battery or reduced motion: still.
Tested: tools/ui-tests/holiday.js (each day, midnight, off again) and the other interface tests, in Chromium. Not on the owner's PC;
memory not measured. The Island dock only takes the colours.

## Skins and the skin marketplace (2026-12-23, released in 2.1.2, Mac to follow)
Owner: "make like a little marketplace where ppl can download/upload skins for the browser just like in opera GX ... host the
marketplace also on github if possible". Settings › Appearance › Skins: Marketplace (search, kinds), Yours, Make one.
- A skin is data only: look settings + one JPEG. `skins/rules.json` is the one list of what's allowed; src-tauri/src/skins.rs and
  tools/skins/market.py both read it. New look setting that skins may hold: one line there (tests compare it with settings.rs).
- Discord: `.github/workflows/skin-previews.yml` runs `tools/skins/previews.py` (takes the little Seek from site/skins.html with Chrome) and puts
  one picture per skin on the branch `skin-previews`. The Seek Discord bot shows them in its skins channel. Changing `.sk-mini` changes them too.
- The marketplace is `skins/` on main, read from raw.githubusercontent.com when the page is opened (no account, nothing sent).
- Sharing: ⋯ › Share opens GitHub's form filled in; skins.yml checks it and answers; the owner adds the label `approved` and it goes
  live by itself; `removed` takes it out. How-to: skins/README.md.
- On the web: realdoy.github.io/seek/skins.html (German: ?de), linked from the main page. site/skins.js reads the same index.json live, so an
  approved skin shows up without a deploy, and builds the .seekskin file in the browser. Its little previews copy ui/skins.js and ui/skins.css.
- Putting one on keeps your old look (skin-before.json, picture too); "Take it off" brings it back. Layout changes only if you
  switch on "Skins may change the layout". Skins can't hide the address, tuck the bar away or use unreadable text.
- New in Appearance: Glow, Pattern, and "Two colours" for the new tab. 12 skins by Seek, pictures drawn by tools/skins/make_starters.js.
- Checked: skins.rs tests, tools/skins/test_market.py, tools/ui-tests/skins.js and all other UI tests, cargo check for Windows.
  Not tried on the owner's PC.

## Edit mode (2026-12-23, main, NOT released)
Owner: "add an edit mode where u can drag every UI element and reshape/size them to make it fit your liking!!!"
Open it: right-click an empty bit of the sidebar, the bar or the new tab; Settings › Appearance › Layout or Toolbar; Ctrl+K "Edit mode".
- Drag any part: buttons one by one, address, pins, space name, profile, new tab, tabs, now playing, space dots, window buttons.
  Sidebar and bar snap to lines; on the new tab screen things stay exactly where they're dropped. Pull corners, or use the sliders (width, height,
  roundness, size). The sidebar's edge: its width, or drag it across to the other side. The bar's edge: its height.
- Drop on the panel = put away (it waits there). Undo, redo, Cancel (all back), Reset all. Keys: Tab, arrows, Delete, Ctrl+Z, Esc.
- Tabs, Settings and the window buttons can't be put away. Each layout keeps its own arrangement; the new tab screen is shared.
- The Floating layout's dock is a window of its own: only its edge (top or bottom) can be chosen.
- Files: ui/arrange.js (what's where, checks every name and number), ui/edit.js (the editor), ui/arrange.css.
Tested: tools/ui-tests/edit.js (all layouts, made-up settings) and the other UI tests in Chromium; cargo check for Windows. NOT tried in the
real app or on the owner's PC.

## Settings: 9 pages instead of 22 (2026-12-23, main, not released, for 2.1.2; owner said yes to the pictures)
Owner: pleased with the settings, "but there are just A LOT". Every setting is still there; only the order changed.
- panels.js `PAGES`: a page has parts, shown as tabs under its title. Parts keep their old keys ("passwords", "sites"), so
  every `Seek.openPanel("settings", key)` still works. New setting page = one line in PAGES, one in `draw`, one in KEYWORDS.
- Basics also has copies of what people look for first (theme, layout, new tab, text size, ad blocker, sleep, import): owner found
  basic settings "a lil too hidden" (2026-12-23). A copied row has `data-copy`, so search shows the original only. Fewer folds too.
- `Seek.ui.more(title, ...rows)`: rarely used rows, folded away. Search opens the fold a found row is in.
- Moved: Downloads into General; reopen tabs into General; HTTPS and clearing history on close into Privacy; the new tab
  background into Appearance > New tab. Settings opens on General. The custom search address shows only when "Custom" is picked.
- Tested: tools/ui-tests (new settings.js) in Chromium. Not run on Windows. site/app.js still says "Settings > AI agents":
  change it to "Settings > AI > Agents" when 2.1.2 is out.

## 2.1.0 (2026-12-23): released for Windows, Linux and the Mac (beta), on the owner's word ("publish ALL")
Everything on main. The sections below down to 2.0.2 that say "not released" are in it. Text: docs/release-notes-2.1.0.md.

## Profiles open in the same window (2026-12-23)
Owner: "mache auch, dass die einzelnen profiles innerhalb des selben fensters geöffnet werden anstelle dass ein ganz neues
fenster geöffnet wird". Switching (face menu, Ctrl+Shift+U, Ctrl+K, Settings, a new profile) now changes the window you're in:
- swap.rs: the other profile's window comes up unseen, at the same place and size (also full size), shows once its interface is
  drawn, then the old one hides. Each profile is still its own process and folders, so nothing is shared.
- The profile you left stays ready for 5 minutes (going back is instant, half-typed forms survive), then closes; sooner when
  memory is short, never if tabs never sleep. Music, downloads, a working agent, private and kept-awake tabs hold it open.
  Closing the window you see closes the ones out of sight too.
- Settings > Profiles: Switch, and "New window" for two profiles side by side. If a profile already shows in a window of its
  own, switching to it brings that window forward instead.
- Known: an AI app connected to a profile can only reach it while that profile runs, so about 5 minutes after you switch away.
Tested on Linux and on GitHub's Windows machine: tools/smoke/profiles.py with real clicks (one window, place, full size, keyboard, closes by itself, starts again). Not tried on the owner's PC, nor: making or deleting a profile, music, two screens.

## The dunes banner (2026-12-23): live on the website
Owner: loves the banner with the logo and "Browse your way." over the dunes, wants it on YouTube and more on the website.
- Website: top of the page and above the footer (`.banner`, style.css; site/art/lockup.svg over art/dunes.svg), dunes behind
  the first screenshot, and the share picture og.jpg. home/ (realdoy.github.io) still has the old share picture.
- Pictures for other places: `node tools/make_banner.js` writes og.jpg and assets/banner/ (YouTube size, 1800x720).
- The logo with the tagline under it, as outlines: assets/logo/brand/stacked-tagline-black.svg.

## "Save password?" that did nothing (2026-12-23, main, not released)
Owner: "sometimes you cannot save a password even when you click on it". Reproduced in Chromium, then fixed:
- A site that sent the sign-in twice (a second try, a reload) replaced the offer but not the card on screen: Save, Never here
  and the X did not close it, and a second Save saved nothing. Cards are now tied to their own offer (`putCards` in extras.js).
- Any change to another card (an agent's next step) rebuilt all cards and lost the click being made. Only the changed one is redrawn.
- "Show password" makes the field a text one: fill.js then sent nothing, or an earlier half-typed password. It still knows the field.
- "Password saved" was said even when the file could not be written. `store::write` tries four times; if it still fails, the card
  stays and says so.
- Checked: tools/ui-tests/passwords.js (8 of its checks failed before), the other UI tests, cargo check for Windows. Not tried on the PC.
- Known gap: sign-in boxes inside a site's own components (shadow DOM) are still not offered for saving.

## Clearer Liquid Glass, tabs included (main, 2026-12-23, for 2.1.2, NOT released)
Owner: "the liquid glass isnt working as good as in the repo.. pls fix", "add the liquid glass to this too" (the tab column),
"make the customisation way better".
- Why it looked worse: our glass had 50-84 % colour of its own and 3.5 px blur, his 20-46 % and 0.6-3 px. Now 27-40 % and 2 px
  (0.6 px on the new tab). `look()` in liquid.js picks light or dark glass and how clear from what's behind (page picture or
  wallpaper): over a dark page light glass turns dark (`.glass-dark` flips the text) instead of milky; dark glass over a white page
  dims it instead of covering it. The tone is remembered for the tab, so its menus open in it.
- Tabs, address field, pins, now playing: rim, depth and light in plain CSS. The window's own see-through is painted by Windows,
  so nothing in the page can bend it. Switching tabs: the highlight slides there as his real lens (`glide()`), hidden at rest.
- Settings: Glass look (Clear / Balanced / Frosted, `liquidStyle`), Bend (`liquidBend`), with a live sample. They replace the
  "Blur behind menus" row while Liquid Glass is on.
- Two copies of the picture per filter (one before), as less blur shows jagged edges; the command bar keeps one.
- Tried on the owner's PC (10277ff, one test window, 100 % scaling, 2026-12-23): menus bend clearly, tab lens smooth 12 of 12, page
  comes back. GPU process: search closed 176-191 MB, open with glass 332-341, open without 247-250, 178 again 30 s after closing.
- Fixed after it, and seen fixed on the owner's PC (e6a4d0c, second try, 2026-12-23):
  - White, then dark, on the first search over a dark page: the tab's hover picture now tells the tone beforehand (`foresee()`). Without
    hover pictures (setting off, or in the first second of a page) it can still happen once per page.
  - Menu over the tab column took the page's dark tone; a theme change left open surfaces without any ground.
  - Names shown twice with see-through on: menus over the tabs get the frame's colour in between; the lens carries a copy of
    the tabs and cuts the real ones out under itself.
  - Page words distracted behind search: the command bar is softer now (5 px, 36-50 % colour), menus stay clear. One copy
    of the picture again for the bar.
  - One dark frame in 12 openings: the page waits one more frame before it hides. Cause not proven.
  - The Bend sample has stronger lines, so the difference shows.
- Second try, memory: GPU process with search open 241-252 MB with glass (332-341 before), 214-258 without, 162 MB 30 s after
  closing. Readings wobble; glass itself 0-27 MB. Menus were opened by script. Search within 1 s of a page loading still flashes white.
- Changed after it, NOT seen on Windows: when the theme changed under an open menu or hover card, its ground faded in over 0.14 s and
  the text stood on nothing meanwhile. It is there at once now (glass.js failed before, passes now).
- Checked: glass.js 43, children, bars, leaks, layouts, welcome, settings, edit, pagelook. No Rust change since the PC try.

## Liquid Glass by Joschy186 (released in 2.1.0)
Owner: "My friend made this github repo add it to the browser so we have real liquid glass. Let the Users know we also use his
plugin!" His two files are in ui/liquid-glass/, unchanged; ui/liquid.js and liquid.css put them on the command bar, menus, the
downloads card, the tab preview, and the new tab's field and shortcuts. Setting: Appearance > Glass > Liquid Glass (on for
Windows, off on Linux/Mac, where WebKit can't bend what's behind). Credit: that row, About ("Made together"), the
"credits" easter egg, README, website footer.
- Checked: tools/ui-tests/glass.js (with Seek's CSP), all other UI tests with it off and on. Chromium, no GPU here: opening the
  command bar costs one 75-120 ms step, a menu up to 60 ms, typing nothing measurable. see below for Windows.
- Tested on the owner's PC (release build of de0e21f, test copy, 100 % scaling): glass shows everywhere, switch and links
  work, page always comes back. Found: page flashed grey 40-100 ms on opening (6 of 6, 0 of 6 without glass); placeholder contrast
  1.2 over dark pages; about 100 MB more in the GPU process (262-276 -> 358-368 MB with the bar open; whole-app readings
  wobble by 90 MB); GPU use under 0.3 % (bar), 2 % (new tab with snow, 0.5 % without); white scrollbar strip.
- Changed after it: the surface opens plain and turns to glass only after `cover_ready`; one copy of the picture per filter
  instead of four (`thin`); glass gets thicker over pages that go against the text (`against`, all text at least 4.5:1 in
  glass.js); stronger bend, less blur; scrollbar; lighter shortcut circles in dark.
- Second try on the PC (1254b51): grey flash 0 of 6; GPU process with the bar open 206-211 MB against 162-163 MB without glass
  (one more reading without, 219, came right after other tests), given back 30 s after closing; typing about as without glass;
  contrast 5.6 or more in light over a dark page. Bending on the bar is subtle at normal size; split view has no page picture, so nothing to bend.
- Changed after that, NOT seen on Windows: the bar flickered in brightness while turning to glass (the library's own thin fill
  was animated to Seek's); lighter circles under black shortcut icons in dark.
- His repo is MIT since 2026-12-23; the notice is in ui/liquid-glass/LICENSE. BridgeOne (his Claude <-> ChatGPT app) isn't needed for this.

## Less Edge (2026-12-22): on main (owner's yes: "next version"), NOT released, tested on the owner's PC
Owner: "Weniger Edge-Look durch WebView2, alles schick, schlicht und besser." What the engine drew in Edge's look, now Seek's (Windows):
- **Right-click menu on pages** (pagelook.rs `menu`, scripts/pagemenu.js): the engine's own list, drawn by Seek in an isolated script
  world (the page can't see or press it). Edge's Share, Web capture, Web select and QR code entries are left out. Other entries
  (Ask AI, VirusTotal) are added to `args.MenuItems` before `pagelook::menu` is called; keep that call last, in one handler.
- **Find on page**: find.js (from Linux/Mac) on Ctrl+F, F3, Ctrl+G through scripts/findkey.js. A page that uses Ctrl+F itself keeps it.
- **Link address** in the corner: scripts/linkpill.js. **Page can't be reached**: a card in the interface (`Tab.failed`, `browser::reveal`).
- **Scroll bars**: slim, over the page (`extensions::scroll_bars`, must be the same on every webview).
Tested: the scripts in Chromium (tools/ui-tests/pagelook.js), the error card, all UI tests. On the owner's PC (2026-12-23, a test
copy with its own data folder, driven over DevTools, German Windows, screen at 100 %): start, Settings, popup, Island, menu, find,
link address, error card, certificate warning, scroll bars. Fixed there: a click outside didn't close the menu; Esc and arrows did
nothing after a right click in a frame; "More tools" opened nothing on links; "new window" wording only changed in English; F3,
Ctrl+G and Ctrl+F inside the find box. Twice in that test a right click showed no menu. Likely
cause, found after and fixed: the link address going away counted as the page touching the menu, which closed it (test in pagelook.js).
Real mouse and keys on GitHub's Windows (tools/smoke, workflow `windows`): the menu five times after resting on a link, Open link in new
tab, the VirusTotal entry in it, Ctrl+F on a page (Seek's box) and in a PDF (Edge's box).
Engine labels are in Windows' language, so go by an entry's name, not its label.
Still the engine's: PDF viewer, print preview, alert/confirm boxes, the box for saved form entries, certificate warnings (on purpose),
find in PDFs and pages that are mostly a frame, developer tools.

## Check with VirusTotal (2026-12-22, not released)
Owner: "add a virustotal checker with right click also for downloads". virustotal.rs; Seek only opens VirusTotal's own page in a tab.
- Link: right-click > "Check link with VirusTotal". Not offered for local addresses. A link that looks private (token, code,
  reset, invite...) opens the "Check a link" window first, because what VirusTotal checks is public.
- Downloads: right-click a file, or the shield on it. Finished: only its SHA-256 is sent. Waiting for "Keep this file?" or
  not finished: the address it comes from. A card explains VirusTotal's "Item not found".
- Fixed: Ctrl+K > "Check link on VirusTotal" stopped at an address VirusTotal's page didn't open (it must be encoded twice).
- Checked: Rust tests, cargo check for Windows, Downloads and the window in Chromium with a stubbed Tauri, VirusTotal's
  addresses for a known link, an unknown link, a known file and an unknown file.
- Tried in the real app: on Linux a link and a download, menu to VirusTotal's result. On a Windows machine at GitHub the
  link was checked the same way (entry below "Copy link"). Not tried on the owner's PC.
- The Mac's page right-click menu has no entry yet (Downloads there does).

## "Buy us a coffee" (2026-12-23, main, NOT released in the app)
Owner: add donating to Seek "but subtle". One line in Settings > About Seek (`Seek.coffee` in extras.js; empty = no line) opens
https://ko-fi.com/realdoy in a tab. Also a link in the website's footer, the README and .github/FUNDING.yml.
Tested: UI tests in Chrome. Not tried in the real app, nor from the separate Settings window.

## Phone preview's list of sizes (2026-12-22): fixed, not released
Owner: "fix the Action - phone preview", its pop-up at the top left sometimes doesn't work. Cause: after a Ctrl+K action
the page got the keyboard back 60 ms later; a menu closes when Seek loses the keyboard, so with a side column the list
vanished as it appeared (with tabs on top it stayed). Now the page only gets the keyboard if the action opened nothing
(palette.js choose), and the list opens over the middle of the page (openMenu without x, y). The action is only offered
with a page open. Tested: UI tests in Chromium (children.js, failed before). Not tried on the PC.

## Right-click selected text: "Ask AI about selected text" (2026-12-22, main, NOT released)
Owner: select text, right-click, a button that takes the text to my AI. It opens the same card as Ctrl+Shift+A.
- `page_menu` in webview2.rs (the one ContextMenuRequested handler) and in webkitgtk.rs adds Seek's items to the engine's own
  menu. New right-click items go there, with `add_item`. Nothing on the Mac yet.
- Not in private tabs, the AI's own chat, or password boxes (seen by the engine's own Copy being grey).
- Windows gets the text from the menu, so text inside frames works too. Text boxes, and all of Linux, ask the page
  (`selected_text`), which doesn't see frames.
- Fixed with it: after Ctrl+Shift+A the keyboard stayed in the page, so the question couldn't be typed without a click.
Tested in the real app on Linux (entry, card, typing, Esc, password box). Windows: compiles only, see todo.md.

## Branch joined with main, checked again (2026-12-22, on main since 2026-12-23, NOT released)
Owner: "fix everything, make tabs with sounds not go asleep, update it so it fits for newer stuff", "check for security issues and other bugs".
- main (2.0.2, Linux, Mac, music stays awake) is merged in. The security fixes now hold in the Linux and Mac engines too.
  `locker.rs` is the synced list of passwords and cards; `vault.rs` is the encrypting per system.
- Sound: the early sleep counts from the last sound, skips a tab that plays (or a music site that says so) and one set to
  stay awake; those don't take one of the kept places either (lifecycle.rs `quiet`, `behind`).
- Bugs fixed: "Close old tabs" counted from when you opened a tab, not when you left it; a muted tab came back loud after
  sleeping; a tab that crashed while playing never slept again; a crashed split half came back blank; a slow frame's typed text
  was missed; the Mac kept history on Cmd+Q with "clear on exit"; Safari import hid what had worked if one part failed.
- **Security, Linux and Mac (also in the released 2.0.x there): a page could get another site's saved password.** It sent the tab on
  to that site and asked while it was still loading: Seek believed the address of the view, which is the next site's by then.
  Shown with the real Linux app, and gone now: every message says itself where it came from, in Seek's own script world
  (webview2.rs `Message`), and permissions ask the page too. Windows never had it (WebView2 names the sender; now also checked
  when you fill a login or card by hand, `post_secret`). Test: tools/smoke/steal.py.
- Smaller ones: "now playing" goes by the view's address (a page could name Spotify and wear out your Spotify access); a popup's card fields and icon no longer count as its tab's; Seek's folder is only readable by you (Linux, Mac);
  another browser's data is copied into that folder and not the shared temp one; a Mac page without an address can't look like
  Seek asking; web pages can't open your files in a tab; a zip can't fill the memory; "Save as" on the Mac keeps the old file
  until the new one is there; two Seeks starting together keep one password key; a private download on the Mac stays out of the
  list; the job with the signing key runs only GitHub's own steps.
- Windows at GitHub (real app, this branch): everything passed. Six pages of 60 MB+ on "Sooner": 678 MB, after three minutes 487 MB;
  again with the final code (673 to 484 MB): the playing tab was never frozen, the one with typed text stayed. Linux and Intel Mac
  passed too; GitHub had no Apple-chip Mac free. No real sites or the owner's PC measured yet.
- New: tools/smoke/sleep.py opens six real pages, plays a tone in one, types in another, waits three minutes and looks who sleeps.
  It runs in the `windows` workflow and prints the memory before and after.

## Less memory with many tabs (2026-12-22, on main since 2026-12-23, NOT released)
Owner: "make it so the browser uses less ram". Loaded background pages are most of it (10 frozen tabs ~1.65 GB, 9 of 10
asleep 1.05 GB), so tabs used longest ago sleep sooner when many are loaded (lifecycle.rs `too_many`, settings.rs `keep_loaded`):
- Normal: the last 3 behind stay, older ones sleep after 5 min (all still after 15). Sooner: last 1, 2 min. Later and Never:
  as before. PC memory 85 %+ full (not on Never): last 1, 1 min.
- Only when nothing is lost: WebView2 agreed to freeze the page (it refuses for calls and other busy pages), nothing typed
  in it or its frames (scripts/draft.js, asked just before freezing), not private, no download running. A page with typed
  text still sleeps after the normal 15 min, as before.
- Pages leaving split view or opened in the background now also get WebView2's low memory target (they didn't).
- Checked on Linux: cargo check for Windows, 59 + 1 Rust tests, all interface tests, draft.js in Chromium (13 cases).
  Expected ~400 MB less with 10 tabs after 5 min (about 6 asleep x 70 MB, from the older numbers): an estimate, not a measurement.

## Security and bug check (2026-12-22, on main since 2026-12-23, NOT released)
Owner: "Debug check for security breaches or any other problems". All the code was read; what was found is fixed below.
Checked on Linux only: builds for Windows (cargo check, without import-history), 58 Rust tests, all interface tests
(new: tools/ui-tests/guards.js). **Nothing was run on Windows**: do the PC list at the top of todo.md before a release.
- Seek's own interface (`http://tauri.localhost`) could be opened in a tab, where every command worked: a page could aim
  clicks at it and an AI agent could read saved passwords through it. No tab or popup opens it now, and main.rs refuses
  commands from any webview that isn't Seek's own.
- AI agents: could open `file:///C:/...` and read files; now web pages only. A malformed call crashed all of Seek. Values of
  card, code and password fields are left out of what they read. Gemini ran with --yolo (any command on the PC); not any more.
  Stop now ends the whole program. Their config files are backed up once, and never overwritten when they can't be read.
- Passwords: a page got the logins of its parent site too, and a frame from another site got its own. Now only the exact
  site; related ones from the key button. Cards: Rust decides which frames are a payment company's, not the frame.
- Lost data: a changed or deleted password came back at the next sync; a missing sync file emptied bookmarks and the reading
  list; a vault that couldn't be read was replaced by an empty one (vault.rs, sync.rs, store.rs).
- Pages: at most 8 popups and 20 new windows or tabs per 10 s; popups stay on screen and carry their site in the title; long
  titles, icons and addresses are capped; permission cards take no click in their first half second and wait in order; a
  long address loses its beginning, not its end. Private tabs no longer leave zoom, hidden elements or downloads on disk.
- Small ones: the tour closes even if saving fails; one failed list no longer hides the start-up cards; Esc while dragging a
  tab outside the window doesn't tear it off; settings search with &; icons that don't load in the dock.

## 2.0.2 (2026-12-22): released for Windows, Linux and the Mac (beta) on the owner's word ("push to release! now"). Music stays awake
Owner: "my spotify should never go to sleep when musi is running". Cause (from the code, not seen on the PC): the wait before
freezing and sleeping counted from when you left the tab, and only sound at that very moment protected it. So a tab left long
ago could be frozen or closed in the silence between two songs. Now (lifecycle.rs `next_step`, Tab::plays_music):
- the wait counts from the last sound, for every tab (also for "Close old tabs");
- a music site (music.rs `is_music_site`: Spotify, Apple Music, YouTube Music, SoundCloud, Deezer, Tidal, Amazon, Qobuz)
  that says it's playing never freezes, sleeps or closes, and "Sleep all other tabs" skips it. Paused: the usual waits.
- Other sites' "playing" doesn't count: silent looping videos say it too, and would cost memory.
Tested: Rust tests on Linux, cargo check for Windows. Not tried with real Spotify.

## 2.0.1 (2026-12-22): released for Windows, Linux and the Mac (beta). Safari import, welcome tour without extra buttons
Owner: "add import from safari!!", "once you click next it works!", "after that publish!". Tested: UI tests, the real app on
Linux (Firefox through the tour; a made-up Safari zip through Settings), smoke tests at GitHub on all three systems. Not
tested: a zip that Safari itself made. Windows is released from the owner's PC (signing key), with the text in docs/release-notes-2.0.1.md.

## 2.0.0 (2026-12-22): released, with permissions, Claude's own window and the final audit in it
The sections below that say "not on main" or "not released" for those parts are from before this release.
Worked on Windows: 48 Rust tests, installer, data from 1.9.1, profiles, permissions, side panel in 6 layouts.
Found, fixed and re-tested on the PC (build b7aec3b): Slim bar's hidden toolbar flickered at the edge; the top bar's hover card
froze the page (now not for the tab you're on, a tab just clicked, or while the page plays sound); no room for tabs in a
narrow window; Island's dock hid at once and stayed hidden after turning "Hide it when not used" off.
Test copies can have profiles: SEEK_DATA_DIR + SEEK_TEST_PROFILES=1.
Final audit (same day, interface only; checked in Chromium: layouts x sizes x light/dark x scaling 100-200% x looks):
- Settings kept every old panel in memory (a document key listener per opening): one listener for good now, and
  tools/ui-tests/leaks.js guards it. The body-wide watcher that set `draggable` is gone.
- Small windows / big scaling: command bar and its list ran off screen, Settings squashed (now container queries on
  .panel: 780 px controls wrap, 640 px icon-only list), permission cards pushed the window buttons away, space dot cut.
- With more tabs than fit, the tab you switch to scrolls into sight and the wheel scrolls the top bar's tabs.
- Island and a folded column never showed cards (permissions, passwords to save, an AI's questions): they get a line of
  their own beside the page now (#ask-bar, browser::set_asking). A top bar that hides itself comes out for them.
- Split view: choosing another partner, closing or moving one half left the other page stuck on top (browser.rs,
  other_half / put_away).
- Seek could freeze for good while the AI chat went from side panel to window (seen on the PC with 28 tabs). Cause, from
  the code: Webview::reparent off the main thread. Always use browser::reparent; tabs moved to another window too.
- PC test of 3f85ed0 passed (freeze gone in 150 switches, 28 tabs, real keyboard and mouse 15/15). After it, small ones:
  an extra window closes with its last tab, the space menu's colours, a question first before deleting a space that has
  tabs, the dock in a very narrow window, a question above a folded Slim bar.
- Then: deleting a space from its menu closed its own question (dismiss.js gave the page the keyboard); a middle click on
  a tab or space was lost while the page had the keyboard (now press + release by id, like the left button).
- Last PC build tested: 95c4254. Only 414e2e5 (dock: middle click keeps pinned tabs) came after it, checked in Chromium.
- Known, left as is: a tab opened only for a download stays empty; real Windows display
  scaling, Claude signed in and its microphone question are untested.
- Settings > Music added a Spotify listener per opening (fixed; the test stand-in now keeps every listener).
- Screen readers: every control has a name, switches and choices say their state (Seek.speak in panels.js).

### Benchmark 2.0.0 against 1.9.1 (2026-12-22, owner's PC, perf.ps1 defaults, 2 runs each, private MB, averages)
| | 1.9.1 | 2.0.0 | spread within a version |
|---|---|---|---|
| Empty | 280 | 281 | up to 19 |
| 10 pages | 1916 | 1901 | up to 104 |
| 10 pages after 6 min | 1602 | 1653 | up to 88 |
| CPU after 6 min, % of one core | 12.8 | 14.0 | up to 15 |

No measurable difference; two runs would not show less than about 100 MB. seek.exe 9.9 -> 10.3 MB. perf.ps1 and
compare.ps1 now allow "Your agent" in their throwaway profile: without it 2.0.0 asks, opens no pages and looks far too good.
That change to the two scripts itself has not been run (the runs used a private copy with the same idea).

## Permissions that are remembered (branch claude/project-thread-uth92r, 2026-12-22, for 2.0.0, not on main yet)
Owner: "Remember permissions and eliminate repeated Allow prompts", to be in before 2.0.0 is released. permissions.rs is
rewritten and is the one place that decides; permissions.json in each Seek profile's folder.
- Five answers on the card: Allow once (until the page is left), for this session (until Seek closes), Always allow, Block
  (until Seek closes), Always block. X = not now. In the top bar: a list + OK.
- Websites: kept per exact origin (scheme, host, port), per space with separate logins, per kind. Private tabs: memory only,
  gone with the last private tab; an "always block" also counts there. "Read and change files" can't be allowed for good.
- Bugs fixed: WebView2 also saved every answer in its own profile (SavesInProfile is on by default), so "don't remember"
  was remembered and Settings couldn't take it back; camera + microphone cards replaced each other; X blocked for good;
  private tabs wrote to sites.json; popups used WebView2's own box; requests of closed pages were never answered.
- Notifications: saved answers are also put in WebView2's profile (SetPermissionState), because pages read
  Notification.permission before they ask. Other leftovers there are cleared once per run and space.
- AI apps: read / act / upload, per site or everywhere. Apps connected before (agents::status) and apps you Connect in
  Settings get all three; anything else asks on a card, and the call waits up to 35 s. list_tabs leaves out sites the app
  may not read. A routine started by an app needs what its steps need. A new capability in CAPS asks again by itself.
- Extensions: extension_check downloads and says what it can do; extension_add adds that same copy after a yes. Adding it
  again shows only what is new.
- Settings > Permissions (new): change, remove, Reset all with a question. The rows moved there from Settings > Sites.
- Old answers in sites.json move over once (https only; www too for a bare domain; not to spaces with their own logins).
- Checked: cargo check for Windows; 13 tests of permissions.rs in a small Linux crate, plus the real file across process
  restarts and two profile folders; the cards and Settings page in Chromium with a stubbed Tauri. NOT built or run on
  Windows: see todo.md for what to try.

## Claude in its own window (branch claude/project-thread-ju1gil, 2026-12-22, not on main, not released)
Owner asked for a standalone assistant window on Ctrl+J. Built: assistant.rs (see decisions.md), Settings > AI chat
(opens in own window / small window / side panel, last or new chat, always on top, shortcut hides it, panel width),
right-click on the AI button, three Ctrl+K commands. Default is now the own window, also for people who had the split.
- Checked: cargo check for Windows; all 35 Rust tests on Linux (5 new: links, signing in, last chat, missing monitor,
  panel width); settings page and menu in Chromium with a stubbed Tauri. NOT built or run on Windows.
- Has the permissions branch and the 2.0.0 test build (claude/project-thread-0lp50v) merged in.

## Click outside to close (main, 2026-12-22, not released)
Merged to main at the user's request on 2026-12-22. Browser tests: tools/ui-tests/ (see its README). v2.0.0 isn't published yet (latest release 1.9.1), so a 2.0.0
built from main now includes this: check it first, or build 2.0.0 from 0b47d4b to leave it out.
Owner asked for natural dismissal of Settings and other temporary panels. Owner's choices: Settings, History,
Bookmarks and Downloads are a floating card over the dimmed page; a click on Seek's tabs or toolbar closes the card
and does its job in one click; a click on the page only closes. How it works: decisions.md.
- Checked: cargo check for Windows; in Chromium with a stubbed Tauri, side, side+bar, top, bar above page, Slim
  bar, Island (dock top/bottom), folded column, hidden toolbar and a full-window page area, each at two sizes, plus
  menus, dialogs, select, shortcut recorder, unsaved forms, focus and the Settings window. NOT built or run on Windows.

## Customisation overhaul (main, 2026-12-22, part of 2.0.0, not yet released)
Owner said "Add it to 2.0.0". Never built or run on Windows: test it before release.ps1.
Owner asked for Opera GX / Vivaldi / Arc depth in Appearance, Browser layout and Tabs, all in one go, to end up on main.
- Settings > Appearance (was Look): theme by time, one accent or per space, own background/text per theme with a
  "hard to read" warning, icon colour, tint, gradient, glass see-through, blur behind menus, corner slider,
  compact/roomy, own font, text size.
- Settings > Layout: compact, minimalist, sidebar, auto-hide/height for the top bar, centred address, dock top/bottom.
- Settings > Toolbar (new): drag buttons between Top, Bottom, Hidden; hide parts.
- Settings > Tab looks (new): width, height, shape, active style, icons only, animations, close button, pinned
  style, New Tab place, group fill, hover preview (now also in the top bar), delay, picture.
- Checked: cargo check for Windows; 4 settings tests in a small Linux crate; UI in Chromium with a stubbed Tauri.
  Defaults are pixel-identical to before (side, side+bar, slim, top, dark, compact+square: the last one checked
  after keeping favicon corners as they were). NOT built or run on Windows.
- Not possible: Windows has no setting for how strongly glass blurs the desktop. The toolbar arrangement doesn't
  apply to the Island dock.

## 2.0.0: everything on main (version bumped 2026-12-22, release in progress)
Numa: "build them and publish everything in Version 2". 2.0.0 replaces 1.9.2 (never released): profiles redesign, Slim bar
profile button, New tab -> Start page, Now playing order, Ctrl+K old-page fix. Tried in a test window on the PC first.

## Profiles that feel personal (main, 2026-12-21, not released)
Owner asked for personal, premium profiles. Owner's choices: built-in avatars are a mix of animals/nature and abstract
plus own photos; wallpaper on the new tab only; "custom profile icons" = the profile pictures (no taskbar badge).
- Picture: own photo (PNG/JPG/WebP, crop and zoom, saved as 256 px WebP, original not kept), 24 built-in avatars
  (tools/make_avatars.py -> ui/avatars), any emoji, initials with colour or gradient background, reset.
- Settings > Profiles: cards (drag or Alt+Up/Down to reorder, star, Edit, Duplicate, Delete with a question),
  editor with live preview, Save/Cancel: name, description, accent, theme, wallpaper.
- Switcher: favourites first, description, tick on the active one, dot on open ones. Same face everywhere
  (ui/face.js), also in the Island dock with a single profile.
- Also fixed: the wallpaper-swatch CSS (`.look-gradient i` etc.) matched every `<i>` while that look was on.
- Checked: cargo check for Windows; profiles.rs tests (10) in a small Linux crate; UI in Chromium with a stubbed
  Tauri (crop with PNG/JPG/WebP/9000 px/sideways photo, edit, cancel, create, duplicate, reorder, delete;
  face in all layouts). NOT built or run on Windows.

## Profile button fixed in Slim bar (main, 2026-12-21, not released)
The avatar was squashed with its letter pushed out: Slim bar's space-name chip style matched every `span` in that row,
the avatar's too. Now it styles only `#space-name`. Also: button fits the compact row, long space names cut off with "…",
hover / pressed / open / keyboard-focus looks, a second click closes the menu, and the menu hangs right-aligned under the
button (above the dock in Island).
- Checked in Chromium with a stubbed Tauri: 120 cases (6 layouts, light/dark, compact, 100-200 % scale, window and column
  sizes, column left/right). NOT built or run on Windows.

## Fix: old page stuck after picking a tab in Ctrl+K (main, PR 3, not released)
Seen while filming 1.9.1: after jumping to a tab from Ctrl+K, the next switch (and the dim backdrop of the next Ctrl+K)
still showed the previous page until that tab was closed. Cause: choosing a tab sent `select_tab` and "cover off" at the
same time; the two async commands could interleave so `uncover` re-showed the old page's webview after `select` hid it.
That webview then stayed visible though its tab was "hidden". Fix: the palette sends only `select_tab` for tabs;
`select` now ends the cover itself (clears the picture, cancels pending cover steps); `uncover` re-hides what it showed if
another tab came to the front meanwhile. Checked: cargo check for Windows; built and tried on the PC 2026-12-21
(separate test copy, 13 Ctrl+K pick-then-switch rounds fast and slow: old page never stayed). 1.9.1 not re-tested for comparison.

## New tab goes to the Start page (main, 2026-12-21, not released)
Owner: "If the User opens a new Tab they should get send to the Start page". Ctrl+T and every + button now add (or
return to) a "New Tab" row showing the Start page; typing a letter or pasting opens the search box with it. At start with
no tabs, the search box no longer opens by itself. How it works: decisions.md.
- Checked: cargo check for Windows; screens and keys in Chromium with a stubbed Tauri (side, top, island; light, dark).
  NOT built or run on Windows.

## 1.9.2 (after 1.9.1): Now playing, the current tab first (main, 2026-12-21, not released)
Version on main is now 1.9.2. The owner's friend was releasing 1.9.1 at the time: build 1.9.1 from 43c7457
(`git checkout 43c7457`), which has 1.9.1 and not this change. Then release 1.9.2 from main.
Owner: "show any sound from the tab the user is currently on", then "prioritize any kind of streaming site".
- extras.js drawNowPlaying order: current tab, streaming site in another tab, music app, other tab; when nothing
  plays, paused ones in the same order. See decisions.md.
- Sound with nothing to pause (embedded player, game) shows only Mute. Private tabs show only while you're on them.
- Checked in Chromium with a stubbed Tauri. NOT yet tried on Windows.

## 1.9.1: profiles, better snow, little surprises (released 2026-12-21)

Built on the PC from 43c7457 (clean, one dead-code warning), released with release.ps1 (https://github.com/Realdoy/seek/releases/tag/v1.9.1: setup .exe, .sig, latest.json, Seek.mcpb) and installed with install.ps1; installed seek.exe reports 1.9.1 and runs. Released on the owner's word without the hands-on profiles test from todo.md: that test is still open. install.ps1 kept the old seek-mcp.exe because Claude had it open. 1.9.2 (above) is not released yet.

The merge and its handoff commit call this "Seek 9.1"; that was a typo. Numa says it is 1.9.1. Version bumped to 1.9.1 on main (Cargo, tauri.conf, website news pill); Numa asked to release it. Release notes to use:
`Seek 1.9.1: profiles, snow that piles up, new easter eggs. Profiles like Chrome's (Ctrl+Shift+U). Snow with wind that settles and falls off; type "blizzard" in Ctrl+K. New eggs: boop the animal peeking over the search field, double-click the logo for googly eyes, say hi to the snowman. 10 easter eggs in all.`
Asked for by a collaborator on the owner's behalf: "different profiles like in chrome, make the snow better, hidden cute UI elements".
- **Profiles** (profiles.rs, ui/profiles.js): each is its own seek.exe (`--profile <id>`) with its own data and WebView2
  folder under `...\app.seek.browser\profiles\<id>` (roaming + local). The first one ("main") keeps the old folders:
  nothing moves. List in profiles.json, last used in profile-last.txt (a plain start or a clicked link opens that one).
  Face button beside the space name / in the top bar / in the dock (with 2+ profiles), Ctrl+Shift+U, Ctrl+K,
  Settings > Profiles (create, name, face, colour, delete). An open profile can't be deleted (profile.lock).
  New profiles copy settings + shortcuts, minus sync folder, agent access and upload folders.
  seek-mcp.exe inside a profile's folder only talks to that profile.
- **Snow** (ui/snow.js, moved out of eggs.js): three depths, gusts, crystals, settles on the field/tiles/ground, shaken off on
  hover, pushed by the pointer, snowman after 20 s, "blizzard" in Ctrl+K. "let it snow" now works in any month.
  ~30 fps, ~15 when Seek isn't focused, nothing when the new tab screen isn't showing.
- **Little surprises** (eggs.js, theme.css): cat/fox/bunny peeks over the search field (click to boop), double-click the logo for
  googly eyes, clock at 11:11 etc., dozing z on sleeping tabs. Switches: Settings > New tab > Just for fun. 10 eggs in all.
- Checked: cargo check for Windows; profiles.rs + keys.rs tests in a small Linux crate; UI in Chromium with a stubbed Tauri.
  NOT built or run on Windows.
- Known: installing an update closes other open profiles (they keep their tabs) and reopens only the one that updated.

## Release 1.9.0 (2026-12-21): rebrand + shortcuts + Now playing + seek-mcp CLI
- Built, signed and published on the PC from 0225d78: https://github.com/Realdoy/seek/releases/tag/v1.9.0
  (installer 3.39 MB). Not installed by hand: the owner's Seek updates itself. Not yet checked on the PC.

## Rebrand: new logo, "Browse your way." (released in 1.9.0, 2026-12-21)
- Owner sent a brand kit (paper-plane arrow, own "Seek" wordmark, "Seek | Browse your way." with a mint dot).
  SVGs kept in assets/logo/brand/. All icons re-made with `node tools/make_icons.js`: exe/installer icon
  (icon.ico, icon.png), the Claude plugin icon (pack-mcpb copies icon.png), ui/logo.png (column logo, welcome,
  About, Now playing mark), site logo/favicon/home-screen icon.
- In-app arrow (`SEEK_ARROW`, ui/icons.js) is the new shape, so the downloads button, card, window, the fly-away
  and lean animations and the arrow easter eggs all use it. Site art arrows re-made (tools/make_art.py).
- Website: nav and footer show the brand lockup (SVG, inline); hero gets "Seek | Browse your way." above the
  headline; new og.jpg share picture. README opens with the lockup (dark/light).
- Checked only by renders in the cloud (Chromium). Not built or run on the PC yet. The site screenshots
  (site/shots/*.webp) still show the old logo in the column; retake them after the release.

## Seek from the command line + agent skill (main, not released; 2026-12-21)
- `seek-mcp.exe tools` / `seek-mcp.exe call <tool> [json] [--as <agent>] [--out file.jpg]`: the same tools as the MCP
  server, for agents in a terminal (Ego Lite plan item). With no arguments seek-mcp is still the MCP server.
- Connect for Claude Code / Codex also writes a skill (~/.claude/skills/seek-browser/SKILL.md, ~/.codex/skills/...)
  explaining Seek's tools and the command line.
- Only compile-checked (Windows target); not yet run on the owner's PC. Older branch with the same work on 1.5:
  claude/agent-1.6-superseded (the rest of it was rebuilt on main by other threads).

## Shortcuts you can change (main, not released; 2026-12-21)
Owner: "lets users change key binds- shortcuts. write more in rust so its faster". Settings › Shortcuts is now
a list you can change: click a key, press the new keys (Esc cancels), × = no key, ↺ = back to Seek's key,
"Reset all". New keys.rs holds the 27 actions (incl. 1.8's Ask about selection, Ctrl+Shift+A) and their default keys; your changes go in keys.json (only the
changed ones, as text like "Ctrl+Shift+T") and are turned once into one number table (key code | mods << 8).
- Pages: webview2.rs's AcceleratorKeyPressed now asks keys::lookup (one hash lookup) instead of the old
  hard-coded match; it also takes Alt combos (SYSTEM_KEY_DOWN) and F-keys, so Alt+X / F9 can be shortcuts.
- Seek's own interface: app.js gets the same table (keys_get, "keys" event) and runs the action locally
  (runKey) or through the `shortcut` command, whose names are now keys.rs ids. Ctrl+R / F5 / Alt+Left/Right
  stay built in. Menus and Ctrl+K show the key you set (Seek.keyFor).
- Rules: Ctrl or Alt must be held, or an F-key; Ctrl+C/V/X/Z/A/F/P/R/0/=/-, Ctrl+Shift+Z/V/I, Alt+Left/Right,
  Alt+F4, F3/F5/F7/F12 are refused ("pages and text boxes need it"). A key another action had moves over
  (toast "Taken from X"). Ctrl+1..9 / Ctrl+Shift+1..9 stay tab/space numbers unless you give one away.
- Not synced between PCs (keys.json isn't in sync.rs). Dock (island) tooltips still show default keys.
- Checked: cargo check for Windows; keys.rs logic in a small Linux test crate (defaults round-trip, no
  clashes, move/take/reset/numbers); Settings page + recording in Chromium with a stubbed Tauri. NOT yet in
  real Seek on the PC.

## Now playing redo (main, 2026-12-21, not released)
Owner asked: better music player, "make an app on spotify.com to get a key?", other providers, transitions.
- Spotify Web API (Feb 2026): hobby (dev-mode) apps need Premium, max 5 users, one per developer; a key for
  everyone needs a company with 250k MAU. So Seek ships NO key. Owner chose both: Windows media for everyone +
  optional Connect Spotify with the person's own Client ID.
- music.rs: GSMTC now gives cover (data: URL, read once per song, <=400 KB), album, duration/position with the
  time it was taken (card interpolates; a CSS transition moves the bar, no timer), can_seek; app_seek;
  more apps named (Tidal, Deezer, Amazon Music, Qobuz...); a button press re-reads at once (POKE).
  Soft skip (setting musicSoftSkip, default on): Next/Previous fade the app's own mixer volume
  (Core Audio ISimpleAudioVolume, session matched by exe name in the AUMID) out 220 ms, skip, in 450 ms.
- media.js (tabs): artwork (https only), duration/position from setPositionState or the main <audio>/<video>,
  sent only with other news or a >2 s jump; seekto from the card (media_seek).
- spotify.rs (replaces the Codex 1.8.0 spotify_action version; token file is now spotify.bin): PKCE on
  http://127.0.0.1:43821/callback, DPAPI-sealed tokens; on a new Spotify song one currently-playing +
  /me/library/contains call → ♥ state; ♥ = PUT/DELETE /me/library; Up next = /me/player/queue (6 items).
- Card (extras.js drawNowPlaying): cover + blurred cover wash, bar with times on hover, drag to seek, song-change
  glide (setting smoothTracks), ♥ and Up next with Spotify connected. Rebuilds only when something visible changed.
  Settings › Music: Now playing group (Smooth song changes, Soft skip) and Spotify steps + Client ID box.
- Checked: cargo check for Windows; UI in Chromium with a stubbed Tauri. NOT yet run on Windows (soft skip,
  covers from real Spotify, sign-in).

## Release 1.8.1 (2026-12-21)
https://github.com/Realdoy/seek/releases/tag/v1.8.1 (update feed checked: 1.8.1). Contents:
- Phone preview reworked (owner: "does not work"): 1.8.0 squeezed the page with a device-metrics override.
  Now the tab's webview really gets the phone/tablet size, centred in the page area
  (browser::phone_slot, registry `phones()`), plus a phone user agent (iPhone/Android/iPad by width),
  touch, and a reload; Desktop view gives back the page's own user agent. Checked by hand in a test copy:
  realdoy.github.io switches to its phone layout (even shows "Add to Home Screen"), and back.
- Layouts: "Arc style" renamed "Slim bar" (key stays `arc`); "Side + page bar" (`pagebar`) no longer offered
  (still works if set). Layout page shows five small cards in a row and only the options that apply
  (Island's autohide only in Island; column options not in Top/Island).
- Settings, History, Bookmarks open over the page in the main window again (owner disliked the separate
  window). The `?window=settings` window code is still there but nothing opens it. Clicking a tab closes Settings.
  The panel follows layout changes (placeStage).

## Release 1.8.0 (2026-12-21)
https://github.com/Realdoy/seek/releases/tag/v1.8.0 from aec8912 (installer 3.3 MB, .sig, latest.json, Seek.mcpb).
Update feed checked: latest.json says 1.8.0. Contents: everything in the sections below marked "not released"
(easter eggs, layouts, tab close fix, Codex 1.8.0 work, Ctrl+K finds tabs again). Only smoke-tested in a test copy
(starts, layouts draw); the Codex features weren't clicked through. Claude Code CLI was at its 5-hour limit when the
owner tried Ask AI (not a Seek bug). Google: Search Console shows the sitemap "couldn't fetch" on day one; the file
is fine (200, valid); resubmitted; wait. iPhone: owner asked for a real iPhone Seek; told them it needs the App Store
(paid account + Mac) or sideloading (free Apple ID, 7 days); offered Seek Remote via Tailscale, not chosen yet.

## 1.8.0 work rescued from the Codex copy (main, 2026-12-21, not released)
Codex built "1.8.0" in a separate, non-git copy (C:\Users\numah\Documents\Codex\2026-12-21\new-chat-4\seek)
and never committed or released it (latest release is still 1.7.2). Its base was 5c65019; its 15 changed files
are commit 7486a61 on branch codex-1.8.0, merged into main (edb6e97). Contents: phone/tablet preview per tab
(phone_preview, page menu + Ctrl+K), Ctrl+J "AI chat" beside the page or in its own window (aiWindow),
YouTube fullscreen inside the window (youtubeWindowed), Ctrl+K tab mode is now "Ask AI or find a tab" (Enter asks),
ask AI about selected text (Ctrl+Shift+A, selected_text), VirusTotal link check, site cookie manager
(site_cookies), faster password key (passwords::selected + warm-up), Spotify cover art + progress/seek
(spotify.rs, media_seek, smoothTracks), version 1.8.0. Merge: kept our tab close fix (press+release, covers
mute) over Codex's; easter eggs go before Ask AI in Ctrl+K. Builds; the merged test copy starts and draws.
None of the Codex features have been clicked through on the PC yet. Don't edit the Codex copy any more.

## Layouts with a bar, Arc style; tab close on first click (main, 2026-12-21, not released)
Owner wanted tabs on the side with back/forward/reload and the address on top, then "an option for all of
them" plus an Arc-like one, picked in the welcome tour and changeable in Settings. Layout values now:
side | sidetop (bar across the whole top, column below) | pagebar (bar only above the page, column full
height) | arc (slim 36 px strip with nav + centred address on top of the page card, window controls in the
column, space name as a pill) | top | island. Rust: page_area_of y = TOP_BAR for sidetop/pagebar,
inset + ARC_BAR for arc. UI: #topbar is reused (its tab strip, +, spaces, Claude, settings hidden);
app.js placeBar() puts it exactly over the page for pagebar/arc. Picker: Seek.layoutCards() (panels.js),
little pictures, used in Settings › Layout and the welcome tour. Owner first found the bar "weird"; that test
copy had an empty profile + dark theme. Checked on the PC in a test copy with the owner's own settings:
arc and pagebar draw right. Not yet: folded column / column on the right with these layouts.
Tab close/mute: acted on `click`, which a redraw between press and release swallowed ("still double click
to close a tab"). Now on press + release by tab id (tabRelease), like switching. Not yet clicked by hand.
README + website credit Arc as inspiration.

## Easter eggs (main, 2026-12-21, not released)
Owner: "add easter eggs!". All in `ui/eggs.js` (UI only, nothing runs until triggered; the hidden list is at the
top of that file). Ctrl+K phrases (palette.js asks `Seek.eggFor(q)`, shown above or under the search so real
searches still work): "do a barrel roll" (whole window spins), "hide and seek" (a tiny Seek arrow hides in the
column/top bar for 60 s; click it), "moien" (Luxembourg-coloured arrow confetti), "party", "credits" (Realdoy +
Joschy186), "let it snow" (switch). Konami code anywhere in Seek's UI; 7 clicks on the About logo. Snow on the
new tab screen 1-26 Dec (30 fps, only while that screen shows, off on battery / reduced motion); 1 Jan cheer once.
"Easter egg n of 7" counter in localStorage `seek-eggs`. Effects over a page use `cover` (the page's picture) for
their length. `toast(text, ms)` now takes a duration. Checked: node --check, and every egg in a mock page in a
browser (confetti, hide and seek find, Konami, logo, counter, snow). NOT yet run in real Seek on the PC.

## Menus over the page no longer turn it gray (main, 2026-12-21)
Owner: clicking the Translate globe made "the whole page turn gray". Cause: any menu/card that reaches over
the page calls `cover`, which hid the native page (it can't draw under the UI), leaving the empty stage.
Google translate itself works (checked: github.com -> github-com.translate.goog loads in German).
Now `browser::cover` (single page, not split) first takes a full-size JPEG (webview2::capture,
Page.captureScreenshot), sends it as `cover-picture` {gen, tab, src}; the UI draws it in #cover-pic over the
stage, waits for decode + 2 frames, then calls `cover_ready(gen)` and only then is the page hidden. 700 ms
fallback hides anyway. `uncover` bumps the gen and sends `cover-picture` null; a tab switch also clears it.
Covers every menu, the downloads card and the settings overlay. Checked: cargo check (Windows), node --check.
NOT yet run on the PC: watch that the menu shows with the page still there and no flicker on close.

## Releases 2026-12-21
- 1.7.0 https://github.com/Realdoy/seek/releases/tag/v1.7.0 (from 853c2cb: AI agents round, Your AI, Ctrl+K Ask,
  routines, middle-click spaces, welcome tour AI steps). Went out just before the owner's "wait".
- 1.7.1 https://github.com/Realdoy/seek/releases/tag/v1.7.1 (from c508a65: + background tabs load at once,
  welcome tour once more for everyone below 1.7). Tested in a throwaway profile on the PC first: background tabs
  load (state hidden, title shown, switch instant), tour opens with onboardingDone 1.0.0 and not after Skip,
  Ctrl+K "Ask Claude Code: test", AI agents page has Your AI + Routines with no script errors. Not yet installed
  on the PC by hand (auto-update will). On the PC: claude and codex on PATH, gemini not.
- 1.7.2 (main 4108727 = downloads redesign a1067e1 + bump) NOT released: an .exe download stays at "0 B of 709 KB"
  (file saved complete; with SetHandled(true) BytesReceived/StateChanged never fire, so needsOk() never turns
  true). .zip works, the arrow card and Ctrl+Shift+J window work. Downloads thread is fixing it.

## Downloads redone: Seek's own card, own window, the arrow flies (main, 2026-12-21)
Owner: "i hate the download page" + a screenshot of WebView2's grey downloads box (it popped up for every
.exe/.msi because DownloadStarting set Handled=false for "risky" files). Now:
- Handled=true for every download: WebView2's box never opens by itself. A file that has every byte but isn't
  finishing (Windows waiting for "Keep") shows "Needs your OK" + Check in Seek's list; Check calls
  download_confirm -> ICoreWebView2_9.OpenDefaultDownloadDialog (the box, only then). The column button gets an
  amber dot and the card opens once by itself. PC test of a1067e1 (1.7.2 prep): with Handled=true an .exe
  sends NO BytesReceived/StateChanged events at all (file complete on disk, list stuck at "0 B of 709 KB").
  Fix: poll_download() reads State/BytesReceived every 0.8 s on the main thread while a download runs, and
  the UI shows "Needs your OK" for a program (.exe/.msi/...) that hasn't moved for 2.5 s (or any file stuck
  at full size). PC test of 8fd80d4: polling works, but Check (OpenDefaultDownloadDialog) shows NOTHING for a
  download that was SetHandled(true). So now: SaveFileSecurityCheckStarting (ICoreWebView2_26) is held with a
  deferral and the row says "A program from <site>. Only keep it if you trust that site." with Keep (sets
  SuppressDefaultPolicy) and Delete (CancelSave). Checks that arrive before DownloadStarting wait in EARLY (3 s,
  then Windows' usual rules, e.g. Save as). WebView2 without _26: programs keep SetHandled(false) (grey box).
  PC test of bf3122a: Keep works for an .exe (finishes, file on disk). But the event fires for EVERY download
  (a .zip waited for Keep too): now only program types (is_program) are held; others pass at once. A renamed
  download ("x (1).exe") missed its check: EARLY now also matches in poll_download by the current path, and
  after 3 s attaches to the newest running program without a check. The stall "Check" heuristic is gone
  (that button could do nothing). Delete (CancelSave) not yet tried on the PC.
- The column's downloads button opens a card (#dlpop) inside the side column (no page cover); top/island
  layouts place it by the button and cover the page if it overlaps. Max 6 files, "See all downloads".
- Ctrl+Shift+J / See all: its own window (openPanel("downloads") -> Seek.downloadsPage), by day, search,
  Open folder (downloads_folder command), Clear list, "Ask where to save" switch. Settings › Downloads now only
  has that switch and an Open button (owner: don't put the downloads page in Settings).
- File-type tiles (PDF red, images green, ZIP orange, EXE/MSI blue...), speed and time left computed in JS.
- Branding: seekArrow() in icons.js is the logo arrow; marks are the logo tile (white arrow, dark tile).
  Owner asked: "the arrow flies away! add that for anything that isn't loading": loading = arrow leans
  forward; marks fly off up-right and come back when shown and on hover; a file that just finished flies its
  arrow off and its type fades in; the column button too. Off on battery saver / reduced motion.
- Checked: cargo check for Windows; UI in Chromium with a stubbed Tauri (screenshots in the project files,
  downloads-2026-12-21/). Not yet in real Seek.

## Welcome tour shows again once after updating to 1.7 (1.7.1, 2026-12-21)
Owner: "make the onboarding appear to everyone when they update to 1.7". welcome.js VERSION is now "1.7.0" and
`older()` compares major.minor, so anyone whose onboardingDone is below 1.7 sees it once more (finishing or
skipping writes 1.7.0). extras.js holds back the default-browser card while the tour is due, same rule.

## Background tabs load at once (1.7.1, 2026-12-21)
Owner: "when you open something in a new tab, it doesn't directly load". Tabs opened in the background (links:
middle-click, Ctrl+click, target=_blank; open_url background) were only entries until you clicked them. Now
browser::load_behind makes their webview off screen right away (run_behind, as for agent tabs), waits for the load
(max 30 s), then hides it so the lifecycle can freeze/sleep it as usual. Costs RAM per opened tab until it sleeps.

## Your AI, Ask from Ctrl+K, saved routines (main, not released; 2026-12-21)
Owner: "do 1 and 2 (ask an AI from Ctrl+K, saved routines), improve the AI coworking, in onboarding add a section
to select any AI model and let the user change that later". New ask.rs, routines.rs, routine_path.js.
- **Your AI** (settings `aiChoice`, `aiModel`): command-line agents found on the PC (Claude Code `claude`, Codex
  `codex`, Gemini CLI `gemini`; looked up on PATH, ~/.local/bin, %APPDATA%\npm, WinGet links) or chat sites
  (Claude, ChatGPT, Gemini, Perplexity). "" = first agent found, else Claude's site. Model: Claude Code aliases
  (fable/opus/sonnet/haiku), Gemini pro/flash, anything typed (only [A-Za-z0-9.-_:[]]). Picking a chat site also
  sets claudeUrl, so Ctrl+J opens that site beside the page (browser::claude now treats that host as "Claude").
  Picker: Settings › AI agents › Your AI (Seek.aiPicker in extras.js) and a new welcome step "Which AI should Seek
  ask?" after "Bring your AI along" (cards + model chips).
- **Ask from Ctrl+K**: any typed text gets "Ask <AI>: …" under the search line; "?task" or "ask task" puts it
  first. Chat site: opens site?q=… (Gemini has no prefill: copied to clipboard + toast). Agent: Seek runs it
  hidden (CREATE_NO_WINDOW) in %APPDATA%\app.seek.browser\ai-work, prompt through stdin (never on the command
  line), with Seek's MCP:
  `claude -p --output-format text --strict-mcp-config --mcp-config ai-work\seek-mcp.json --allowedTools mcp__seek --tools "" [--model m]`;
  `codex exec --skip-git-repo-check -o ai-work\last-answer.txt -c mcp_servers.seek.command='…' -c mcp_servers.seek.default_tools_approval_mode="approve" [-m m] -`;
  `gemini --yolo --allowed-mcp-server-names seek [-m m]` (connects Gemini first if needed).
  The prompt includes the front tab's title/address. "ai" events: card "X is on it" (Stop) → answer card (Copy,
  Save as routine) or "couldn't do it" (sign-in hint when stderr mentions login/auth). One run at a time,
  20 min limit, Stop on any agent card kills it (ask::stop).
- **Saved routines** (routines.json): control::call now writes down each action an agent does in a task
  (open/navigate, go, click, type, press_key, upload_file, scroll, wait-for-text, answered ask_user). Refs become
  selectors (routine_path.js: id / data-testid / name / aria-label / placeholder / title, else nth-of-type path,
  relative to its document or shadow root; checked in Chromium, 9/9 elements found again incl. shadow DOM);
  clicks keep their text as `label`. Starts over with each new task (first call after "finished").
  Save: "Save as routine" on the agent's finished card or the AI answer card (name it in the card), or the agent
  calls the new MCP tool `save_routine(name, task)`. Run: Ctrl+K "Run routine: X", Settings › AI agents ›
  Routines (Run, rename, delete; steps on hover), or MCP `run_routine(name)`. Runs as agent "Routines" (own
  space, card "Routine "X" is running" + Stop). Missing element: retried 4× over ~5 s, then by the button's text.
  Upload steps ask on a card which file (4 newest of the same kind in that folder; for "next episode").
  ask_user steps ask again and go on only with the same answer. Stuck: card says which step in plain words,
  "Let your AI finish" hands the routine + steps + error to Your AI (only when it's an agent).
- Checked: cargo check for Windows; node --check of the UI files; card looks in Chromium. NOT yet run on Windows:
  the CLIs (flags taken from their docs on 2026-12-21: Claude Code cli-reference, Codex non-interactive page),
  routines end to end, welcome step.

## AI agents: fewer "Allow?" prompts, coworking, more apps (main, not released; 2026-12-21)
Owner: "make the plugin so you don't have to click Erlauben (Allow), make coworking with Claude / any AI better,
same plugin for different AIs". seek-mcp.rs, control.rs, agents.rs, commands.rs, settings.rs, extras.js, welcome.js:
- Allow prompts: the agent's app decides these, not Seek. What Seek does:
  - Every tool has MCP annotations (title, readOnlyHint, destructiveHint, idempotentHint, openWorldHint).
    Read-only: user_view, ask_user, list_tabs, read_page, screenshot, wait, scroll. So Claude can sort them into a
    read-only group to "Always allow" at once, and Codex's "writes" mode skips them.
  - New setting Settings › AI agents › "Agents don't ask before each step" (`agentsAutoApprove`, ON by default).
    On Connect (and when toggled, via `agents_apply`) Seek writes: Claude Code `"mcp__seek"` into
    ~/.claude/settings.json permissions.allow; Codex `default_tools_approval_mode = "approve"` in its
    [mcp_servers.seek] table; Gemini CLI `"trust": true`. Claude app, Cursor, VS Code, Windsurf, LM Studio have no
    file setting for this: each row says what to click there ("Always allow" etc.).
  - Fewer calls = fewer prompts: open_url / navigate take `read: true` (page comes back in the same call),
    run_steps takes press_key; the server instructions tell agents to prefer both.
- Coworking (new tools):
  - `user_view`: the tab the user has in front + selected text (also inside text boxes, never password fields).
    "This page" now works. Calls with no tabId then go to that tab.
  - `ask_user(question, choices[≤4], allowText, tabId, seconds)`: a card in the column in the agent's colour
    ("Claude asks", buttons, optional text box, "Show me" for tabId, X = dismissed), Seek flashes in the taskbar.
    Waits up to 50 s (seek-mcp's 60 s timeout); then answered:false + askId, call again with askId to keep waiting.
    Stop on the agent card ends the wait. Instructions say: ask_user before buying, sending, posting, deleting, and
    for sign-in / CAPTCHA hand-offs.
  - `press_key(key, modifiers, ref|selector|text)`: CDP Input.dispatchKeyEvent (Escape, Enter, Tab, arrows,
    PageUp/Down, Home/End, Backspace/Delete, Space, one letter/digit, ctrl/shift/alt). Letters/digits refused when
    the focused field is a password field. Meant for YouTube-type dialogs that ignore a JS click (Escape).
- More apps in Settings › AI agents and the welcome tour: Gemini CLI (~/.gemini/settings.json), VS Code Copilot
  (%APPDATA%\Code\User\mcp.json, "servers"), Windsurf (~/.codeium/windsurf/mcp_config.json), LM Studio
  (~/.lmstudio/mcp.json), besides Claude app, Claude Code, Codex, Cursor. Files that aren't plain JSON (VS Code
  allows comments) are left alone with a message. ChatGPT's app only takes online (remote) connectors, so it can't
  run seek-mcp.exe; the page says so and points to Codex.
- Seek.mcpb manifest (pack-mcpb.ps1) lists the new tools.
- Checked: cargo check for Windows; seek-mcp built on Linux and driven over stdio (initialize, tools/list with
  annotations, a call with Seek closed gives the plain "Seek isn't open" message); the ask card's look in Chromium
  (theme.css). NOT yet run in real Seek: ask card answers, press_key in a background tab (CDP key events to a tab
  that isn't on screen are untested), the Claude Code/Codex/Gemini auto-approve writes.

## Middle-click closes a space (main, not released; 2026-12-21)
Owner: "make the different spaces close with middle click". app.js + dock.js only:
- Middle click on a space dot (column, top bar, Island dock) closes that space, like a tab.
- Empty space: closes at once. Space with tabs: a one-item menu at the cursor, "Close "Work" and its 3 tabs"
  (one more click; Island dock uses a plain confirm box), because delete_space closes its tabs too.
- Last space: not closed, toast "This is your only space, so it stays".
- Not yet tried in real Seek (JS syntax checked only).

## Welcome tour: real logos (main, not released; 2026-12-21)
Owner: "add icons to the onboarding" (the letter circles). Browsers and AI apps now show their logo in white on
the brand colour: SVGs in ui/brands from Simple Icons (CC0; loaded only when the tour shows). Not in Simple Icons:
OpenAI (Codex, ChatGPT) uses chatgpt.com's favicon, Edge keeps an "E"; offline or unknown -> letter.
AI step text now says you can connect as many AIs as you like; "Which AI should Seek ask?" says the others stay
connected. Checked in Chromium with a stub (pictures: project files ai-onboarding-2026-12-21/logos-*.png).

## Welcome tour: connect AI apps (main, not released; 2026-12-21)
Owner: "remake the onboarding so you can directly download/install the claude plugin, same for other AIs".
welcome.js + theme.css only, no Rust change:
- New step after search, before default browser: "Bring your AI along". One card per agent from
  `agents_status` (agents.rs decides the list, so agents added there appear by themselves). Installed and not
  connected = pre-picked; connected = ticked and fixed; not installed = "Get it" opens its download page in a
  background tab (URLs in welcome.js `aiInfo`; unknown ids get a grey letter badge and no link).
- One button "Connect Claude app and Codex" calls `agent_connect` for each (turns on claudeControl too) and shows
  each app's own "restart it" message. "Another AI app…" copies the MCP JSON (agent_manual) to the clipboard.
- Checked in Chromium with a stub (pictures in the project files, ai-onboarding-2026-12-21); not yet in real Seek.

## Welcome tour redone (main, not released; 2026-12-20)
Owner: "make the onboarding better, and add the import from opera". welcome.js + theme.css only:
- "Welcome to Seek" (no version number), three small pills under the text.
- Import is now step 2 (right after hello). Every browser found on the PC is a card (badge with its
  colour + letter, no logos; profile count; tick). Pick one or more, one "Import from Chrome and Opera" button
  imports all their profiles. Chrome pre-picked if present, else the first found. Picks survive Back.
  Nothing found -> says so and points to Settings › Import. Chrome's new-tab shortcuts still come with Chrome.
- Look step: theme + colour swatches (colour of the current space). Tabs step: Side / Top / Island.
- New step: search engine chips (Google, DuckDuckGo, Bing, Brave, Ecosia, Startpage).
- Last step shows 4 shortcuts as keys and says the tour is in Settings › About (also Ctrl+K › Welcome tour).
- Arrow keys step through, dots are clickable, Esc closes (the panel now takes focus, so Esc really works).
- Not shown again automatically to people who saw the 1.0 tour (onboardingDone stays "1.0.0").
- Checked in Chromium with a stub (screenshots looked right); not yet seen in real Seek.

## upload_file (main 7901f4f, not released; installed on the owner's PC 2026-12-20)
Owner asked for an MCP tool that puts local files on a page's <input type=file> without the file dialog.
- `upload_file(tabId, ref|selector|text, path|paths[])` (upload.rs, control.rs, seek-mcp.rs): finds the file box
  given, or inside/near it, or the page's file box that takes the file (accept=), also hidden ones and ones in
  open or closed shadow roots (DevTools DOM tree with pierce), and sets the files with DOM.setFileInputFiles.
- Only files inside Settings › AI agents › "Folders agents can upload from" (`uploadFolders`); `..` and links are
  resolved first. The owner's Seek has `C:\Users\numah\Desktop\town-studio\episodes` (set in settings.json while
  Seek was closed; backup: settings.before-upload-folders.json next to it).
- Tested on the PC, release build, throwaway profile, tools/test-pages/upload.html: plain, multiple, hidden behind
  a button (with and without selector), open shadow, closed shadow: all pass (change events with names).
  Refused: file outside the folder, `..\` climbing out to C:\Windows\win.ini, two files into a single box.
- YouTube Studio, owner's real Seek, agent's own space in the background: Create › Upload videos, upload_file with
  no selector and episodes\_test\render\test_sync.mp4 (0.9 MB) -> YouTube showed the Details step ("test sync",
  upload done). Nothing pressed after that; YouTube keeps it as a PRIVATE DRAFT "test sync" (left, not deleted).
  The dialog's X (ytcp-icon-button "Schließen") only showed its tooltip on click; the tab was closed instead.
- seek-mcp.exe in %APPDATA%\app.seek.browser was from 29 Nov: its 4 processes (under claude.exe) were stopped and
  the new copy put in place (lists upload_file). Claude doesn't restart it by itself: Claude Code needs
  /mcp -> seek -> Reconnect (or a new session), the Claude desktop app a quit and reopen.

## 1.6.0 released (2026-12-20)
- Built from main e2641dc with release.ps1, published at https://github.com/Realdoy/seek/releases/tag/v1.6.0,
  installed on the owner's PC with install.ps1 (seek.exe reports 1.6.0 and starts; seek-mcp.exe in
  %APPDATA% was in use by Claude, so that copy is still the old one).
- Smoke test of the release build in a throwaway SEEK_DATA_DIR profile on the owner's PC:
  - Region: pass (Settings › Browsing › Region "Same as Windows"; "apple" -> &hl=de&gl=lu, German results with
    "Apple (Luxembourg)"; apple.com shows its Luxembourg store banner).
  - Agent cursor: pass (Settings › AI agents › "Show the agent's cursor" on; a `type` call through the control
    API showed the orange "Claude Code · typing" cursor and the "Claude Code is working" card).
  - Hide things for good and Opera import: not run in Seek (need real keyboard/mouse; the owner was using the PC,
    so no screen takeover). Opera and Opera GX are installed on the PC: test the import next.
- Website: "New" pill now Seek 1.6; four new items at the top of the full list; Opera in the import panel.

## Hide things for good, reworked (main, not released; 2026-12-19)
Owner (Luxembourgish): "Mach eppes dobai fir sachen emmer auszeblenden" (add something to always hide things).
Seek already had a one-click hider (Ctrl+Shift+H); it is now a proper tool:
- picker.js: stays on until Done / Esc / Enter / Ctrl+Shift+H again, so several things go in one round. Bar at the
  top (count, Undo, Done); red box + label ("Floating box “We use cookies…” · 980×80"). Up/Down arrow = bigger box
  around it / back. Shift+click = everything with the same tag + classes ("All 3 like this"). Ctrl+Z / Backspace =
  undo the last one. Clicks and presses on the page are swallowed while picking. UI in a closed shadow root.
- Each hide/undo is saved at once (webview2.rs message handler); the round's key stays valid until "hide-end".
  The site is now taken from the tab's own address, not from the page's message.
- sites.json keeps entries as `/* name */ selector` (still plain CSS; old bare selectors still work). Entries with
  `{ } ; \` or comments in the selector are refused. css_by_host writes one rule per entry, so one bad selector no
  longer un-hides everything else on the site.
- Page menu (right-click the address): "Hidden on this site (N)…" lists them by name: click one to show it again,
  "Hide more", "Show all N again". Settings › Sites shows names (selector on hover) and "Show all again".
- Checked: picker.js in Chromium with a fake chrome.webview (hide, bigger, all-like-this, undo, second Ctrl+Shift+H
  ends the round, messages as expected, no errors); sites unit test; cargo check for Windows. Not yet run in Seek
  on the real PC.

## Opera import (on main, not released or tested on the PC yet, 2026-12-19)
Owner asked for importing from Opera. Import already listed "Opera" but only found the old layout. Now
(import.rs, panels.js, welcome.js):
- Finds every Opera edition under %APPDATA%\Opera Software ("Opera Stable" -> Opera, "Opera GX Stable" ->
  Opera GX, "Opera Air Stable"...): the main profile is that folder itself, extra profiles in
  `_side_profiles\*` (names from its Local State) or Default/Profile N.
- Opera bookmarks: also Speed Dial, Unsorted bookmarks and "My folders" (custom_root); trash skipped;
  opera://, chrome:// etc. links dropped.
- Passwords straight from any Chromium profile's Login Data: key from Local State (DPAPI), AES-256-GCM
  (v10/v11). v20 (app-bound: new Chrome/Edge) can't be opened -> counted as "locked", the result line says
  to use that browser's CSV export. Opera/Brave/Vivaldi aren't app-bound as far as known: verify on the PC.
- Settings › Import: no Chrome on the PC -> everything found is ticked. Welcome step imports from Chrome,
  or from the first browser found (e.g. Opera) when there's no Chrome.
- Checked: `cargo check` for Windows, with and without rusqlite (rusqlite built without "bundled" only to
  type-check); base64 decoder and edition names tested by hand. Not run on Windows yet.

## Search region fix (on main, not released yet, 2026-12-19)
Owner (Luxembourg): searching "apple" gave results for another region ("apple fl") instead of apple.com/de or /lu.
Seek sent searches with no country or language and WebView2 sent Windows' own Accept-Language, so Google guessed.
- New `region.rs`: language + country from Settings > Browsing > Region ("Same as Windows" = Windows user locale
  for the language, Windows home location for the country; or pick e.g. de-LU by hand).
- Searches get it: Google `&hl=..&gl=..`, Bing `setlang/cc`, Brave `country`, Startpage `lui`. DDG/Ecosia/Kagi/custom unchanged.
- Every webview starts with `--accept-lang=<lang>-<CC>,<lang>` (extensions::browser_args(), replaces BROWSER_ARGS),
  so sites like apple.com pick the country page. Read once at start: a change shows on sites after a restart.
- cargo check (Windows target) passes; not yet run on the real PC.

## Agent cursor (on main, not released yet; 2026-12-19)
Owner asked to see a mouse showing what Claude is doing. Nothing like it existed (only the column card).
- When an agent clicks or types (also inside run_steps), a small cursor in the agent's colour (Claude orange)
  with a "Claude · clicking" / "· typing" / "· scrolling" label slides to the element, then a ring shows the
  click. It waits ~0.4 s before acting only when you can see that tab; in a background tab it just appears there
  (visible if you press Watch). Fades after 8 s idle. Hidden from the agent's own screenshots.
- Drawn by `src-tauri/src/agent_cursor.js` (closed shadow root, DOM + inline style only, no pointer events), so
  strict pages (CSP + Trusted Types) still show it. Same-site frames: placed using the frame's position.
- Setting: Settings › AI agents › "Show the agent's cursor" (`agentCursor`, on by default), also in Ctrl+K.
- Checked: cargo check for Windows; the script in Chromium on a CSP + Trusted Types page (no errors, screenshots
  look right). Not yet tried in real Seek with Claude.

## 1.5.1 released (2026-12-14)
- Saved passwords fix (popups, frames, two-step sign-ins): https://github.com/Realdoy/seek/releases/tag/v1.5.1
- Built with release.ps1 from a clean worktree of main (c2023f0) and installed on the owner's PC with
  install.ps1: %LOCALAPPDATA%\Seek\seek.exe reports 1.5.1 and starts. seek-mcp.exe in %APPDATA% was in
  use by Claude, so that copy is still the old one until the next install (or Claude is closed).

## Saved passwords fix (released in 1.5.1, 2026-12-13)
Owner: "passwords are sometimes not working". Causes found and fixed (fill.js, passwords.rs, webview2.rs):
- Sign-in popups ("Sign in with Google/Microsoft/Apple" windows) had fill.js but nobody listened to it: no
  fill, no save. Now handled; the "Save password?" card shows on the tab that opened the popup.
- Sign-in forms inside a frame were skipped (fill.js stopped in frames). Now they ask Seek through the
  frame's own channel; Seek answers with the logins of the frame's own address. Filled by itself only when
  the frame is on the tab's site, otherwise the list opens when you click the field. Frames don't run the
  page-change watcher (ads), only load + click in a field.
- Sites that empty the form while starting up (React etc.) wiped the fill: refilled up to 3 times if you
  haven't typed in it.
- Two-step sign-ins (Google, Microsoft, Amazon): name step is filled (only fields marked as a username, not
  any e-mail box), the name is remembered per tab for 15 min, so the password step fills the right login
  and "Save password?" gets the name (was saved with an empty name).
- Several logins and the field already had the cursor: the list never opened. Fields in fixed-position
  boxes counted as invisible (offsetParent). Sign-ins sent by a script with no form/button: saved when the
  password field goes away (not when "show password" turns it into text).
- Domain matching uses the public suffix list (`psl`, already built in for the ad blocker): logins of
  another host of the same site (login.example.com on app.example.com) are listed in the key button menu.
  The page itself still only gets its own host, parent or child. No "Save?" again for a login saved under
  google.com after signing in on accounts.google.com; a changed password updates that login.
- Checked: fill.js against 8 test pages in Chromium with a fake chrome.webview (old script failed 5);
  psl matching unit test; cargo check for Windows.
- Tested on the owner's PC (release build, throwaway SEEK_DATA_DIR profile, fake login on localhost test
  pages, DevTools): plain form, frame on another port, popup, two-step and "Save password?" (tab and
  popup, GET and POST forms) all pass. The popup failed at first, for two WebView2 reasons, now handled:
  - window.open first makes a blank page, Seek's page scripts run there and marked the window, and the
    real page loads into the same window object: fill.js now checks https/localhost before marking.
  - WebView2 runs no page scripts on a popup's first page and drops its chrome.webview messages. Seek
    now puts fill.js in itself and empties an outbox fill.js keeps (`__seekDrain`, every 200 ms and
    before each navigation; ids so nothing is handled twice; answers go back through `__seekRecv`).
    A form sent from that first page navigates away before the outbox is read, so fill.js tells Seek
    which fields hold the sign-in and Seek reads the values from the request the popup really sends
    (popup-only WebResourceRequested on documents; the body is read and rewound, the server got it
    intact). Not covered: a submit within ~200 ms of the first keystroke on that page (no time to tell
    Seek the field names), which a person can't do.
  - Once, the test Seek closed by itself after a popup closed; not seen again in 3 repeats. Since then the
    popup's 200 ms timer stops as soon as the popup starts closing (and after 15 min); not retested.

## 1.5.0 (2026-12-13): AI agents get their own space
- Released: https://github.com/Realdoy/seek/releases/tag/v1.5.0 (from c59d6e9), installed on the owner's PC.
  The Claude app's copy of seek-mcp.exe was in use during install, so it's still the old one (the card then says
  "Your agent"): quit Claude fully, Settings › AI agents › Claude app › Connect again, reopen Claude.
  The owner's PC repo keeps a stash "pre-1.5 local changes" (same test-copy guard as main; can be dropped).
- Also in 1.5.0: the address bar follows in-page moves (YouTube/TikTok switching videos, #links), tested 2026-12-13.
- Any MCP agent (Claude app, Claude Code, Codex, Cursor...) opens pages in a space named after it, loading in the
  background; your page stays in front. Background screenshots work (tab parked past the window's right edge).
- Card in the column: "<Agent> is working in its space" + what it's doing, Watch / Take over / Stop; "finished" after
  8 s idle; Stop refuses all agent calls until "Let it continue". Cards only redraw when they change (a click on a
  rebuilt card used to be lost).
- read_page reads web components (shadow DOM) and frames (same-site in place, other sites under `frames`, refs "f2-5");
  new tools run_steps and wait; typing into a hidden field explains itself.
- Settings › AI agents: "Let AI agents use Seek", "Agents work in their own space", Connect buttons (write each app's
  MCP settings, with a backup), "Another agent › Show setup".
- Tested on the owner's PC (throwaway profile, 3 rounds): spaces per agent, card, Stop/Continue/Watch, frames, shadow
  DOM, the three Connect buttons (into temp files). Memory, test copy with 4 tabs (3 agent tabs loaded, agent space
  in front): 11 processes, 1.2 GB working set, 890 MB private. Not yet seen: Codex/Cursor connected for real.

## Owner's hands-on check of 1.4.1 (open)
Checklist for the owner (Claude Doc): https://claude.ai/artifact/6fVznQrdPK8JVJo82kS6N9
1. Sync between two real PCs (OneDrive folder, add/delete/settings, same passphrase, wrong passphrase).
2. A real checkout with a saved card (one plain form, one Stripe/Adyen-type payment box).
3. The Claude plugin in a normal Claude desktop chat (list tabs, open + read a page, screenshot, close).
Results go here when the owner reports back.

## 1.4.1 (2026-12-02)
- Links opened in a new tab (middle-click, Ctrl+click, context menu, target=_blank, window.open without
  size) open in the background right after their opener, in order, same group. Settings › Tabs ›
  "Switch to new tabs opened from links" (off by default). Ctrl+T, command bar and sign-in popups unchanged.
- Search box at the top of the Settings sidebar (Ctrl+F or just type, Esc clears, Enter jumps and flashes).
- Built and released on the owner's PC; not yet confirmed by the owner in daily use.

## 1.4.0 (2026-12-01)
- Island layout, tab groups, sleep all other tabs, memory per tab in the hover card, fuzzy tab search
  (windows, history, bookmarks), PiP from Now playing, battery saver, reading list, per-site zoom and
  always-dark, colour picker / any emoji for spaces, crash card, full-screen video, compact mode, separate
  logins per space, translate (on click), sync through a folder, new-tab looks + own picture, every
  setting in the command bar. Full list: history.md #16.
- Tested by Claude on the owner's PC. Sync only with a temp folder on one PC (merge, deletions,
  encryption, wrong passphrase); never between two real PCs.
- Memory (bench/perf-1.4.json, 10 sites, fresh profile): empty 210 MB (GPU 99, WebView2 browser 34,
  UI renderer 33, helpers 23, seek.exe 16); 10 tabs 1.75 GB; after 6 min 1.66 GB. Idle CPU empty ~2 % of
  one core, 10 tabs ~5-6 %, Seek's own interface ~0 %. Same as 1.2 within noise.
- Not built: PDF notes/highlights (WebView2's viewer has none).

## 1.3.0 (2026-12-01)
- UI refinement pass (theme.css last block): one radius scale, softer shadows, active tab bar in the
  space colour, refined field, command bar, menus, new-tab screen and Settings window; motion off with
  reduced motion. assets/shots and the website screenshots refreshed. Benchmarked in the 3-run comparison
  of 2026-12-01 (site/results.json).

## Claude plugin in real use
- 2026-12-12 (later): checked again from a Claude session on the owner's PC: the `seek` tools are there and
  `list_tabs` returned the owner's real tabs. So the plugin IS installed in the owner's Claude desktop app
  (config-file registration). It is a local plugin (seek-mcp.exe), so it only works in the Claude desktop
  app on the same PC, never on claude.ai in a browser, and it isn't in Claude's public directory.
- Unreleased (main): "Get the Seek plugin for Claude?" card in the column the first time Claude is on screen
  in a Seek run (claude.ai tab awake). Set it up = connect_claude_app (or opens claude.ai/download if the
  Claude desktop app is missing); Don't ask again = `askedClaudePlugin`; X = ask next run. Not shown when the
  Claude app already has Seek and "Let Claude control Seek" is on. Checked in a mocked UI render only
  (Playwright); not yet on the real PC.
- 2026-12-12: a Claude session connected to the owner's PC called Seek's `list_tabs` through the plugin
  and got the real profile's open tabs back. So the plugin answers from the Claude app's side. A normal
  chat (open, read, screenshot, close) is on the owner's checklist above.

## 1.2 (tested on the owner's PC, throwaway profile, DevTools + real mouse input)
- Ctrl+N / new_window: second window with its own column; tabs opened there stay there; each window's
  title is its front tab; restart brings both windows back with their tabs (session.json `windows`).
- Real mouse: dragging a row reorders (was broken: Tauri's drag-drop handler); dragging a row out onto the
  desktop opens a new window with it; onto another Seek window moves it there (top-most window under the
  pointer). Closing a window closes its tabs; Ctrl+Shift+T reopens them.
- Hover card with picture (Page.captureScreenshot when a tab is on screen; a hidden page draws nothing).
- perf.ps1 numbers in bench/perf-before.json / perf-after.json (10 sites, fresh profile).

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
  logo.png/favicon.png come from assets/logo/seek-icon-1024.png. Art behind the product pictures (site/art/*.svg)
  is generated by tools/make_art.py (grainy flat landscapes with the Seek arrow; owner liked anthropic.com's art).
  Since 1.1 (refreshed for 1.3) the hero, split view, command bar, "Make it yours" (light/dark x side/top) and welcome pictures are
  real screenshots (site/shots/*.webp, made from assets/shots/*.png). Fold, reading, extensions, hide and ads cards
  and the feature picker are still small HTML drawings. Retake assets/shots/ when the UI changes and re-run the webp step., published by `.github/workflows/pages.yml` to
  https://realdoy.github.io/seek/ on every push to main that touches site/ or bench/.
- Search engines (2026-12-21): title/description say "Seek Browser"; canonical, Open Graph + Twitter card
  (site/og.jpg, 1200x630, made from light-side.webp over dawn.svg); JSON-LD SoftwareApplication + WebSite +
  FAQPage (the FAQPage block must match the visible "Questions" section word for word: edit both together);
  site/sitemap.xml (bump lastmod on big changes). robots.txt is in the realdoy.github.io repo (Google only
  reads it at the root). The FAQ also says Seek isn't the Android "Seek Browser" or Seekr, because Google's AI
  overview mixed them up. README now opens with "Seek Browser" and the website link.
- Google Search Console (checked 2026-12-22): verified (site/google6dfb87bc3e7f39b0.html, never delete it), sitemap.xml
  submitted 2026-12-21, status "couldn't fetch", 0 pages; the file itself opens fine. Google does list the page.
  Rank that day (de/lu, signed in): "seek browser realdoy" yes; "seek browser" and "seek browser windows" not on
  page 1 (Android app, Seekon, SEEK jobs, Microsoft Store apps). Google's AI even said no Seek Browser for Windows exists.
- Google shows "GitHub Pages documentation" and a globe instead of Seek's name and icon: both are per host name, and
  realdoy.github.io/ was empty. Fix = own domain, or a public repo Realdoy/realdoy.github.io
  with a small home page (WebSite data + favicon).
  Owner chose the free repo (2026-12-22). Live at https://realdoy.github.io/ since 2026-12-22, a copy of
  home/ here (it also holds the host's robots.txt, which names both sitemaps). Change home/ and that repo together.
- German page (2026-12-22): /seek/de/, made at deploy by tools/make_de.py from index.html + tools/de.json (not in git).
  Change English text in index.html or app.js -> change the same key in de.json, or that piece stays English
  (the deploy lists it as a warning). hreflang links both; footer has Deutsch/English and the YouTube channel.
- Repo description/homepage/topics can't be set from a cloud session: owner does it on GitHub (About, gear).
- Download buttons (2026-12-22): Windows (.exe) and Linux (.deb, .rpm as a small link) in the hero and at the end; on a
  Linux PC the Linux button comes first. app.js asks GitHub's API and takes each file from the newest of the last 30
  releases that has it ; tools/bake_downloads.py also writes direct links at
  every deploy (and daily), so a click downloads even when that API fails. Phones: the top button scrolls to the choice. After a release the backup links
  follow at the next deploy; home/index.html has its own by hand (now 2.2.0; the live copy in the other repo still links 2.1.4 when its script can't run). The mini home page (home/) has the same two buttons.
  Since 2026-12-22 the Mac beta (.dmg,
  macOS 14+, blocked until "Open Anyway") is a real button too, first and black on a Mac. When it leaves beta or gets
  signed, change the buttons, the small line, the Linux/Mac question (page + JSON-LD + tools/de.json) and home/. The compare table is about Windows (Linux, Mac: WebKit, no extensions).
- "Compare" section (was "Vergleich", id #compare) draws bars from `bench/results.json` (copied in at deploy, raw main as fallback).
  Shows a "measurements are running" note until that file exists. Since 2026-12-01 it shows the real run
  (Seek, Chrome, Brave, Firefox; Edge not installed): headline cards computed vs Chrome (memory, idle CPU; not disk,
  since Seek's disk excludes WebView2), charts only for metrics with 2+ browsers, and the caveats from RESULTS.md. Never put numbers in the HTML by hand.
  Feature table (ad blocking, open source, usage data, AI assistant, engine) is hand-written: keep it factual.
- Website refreshed for Seek 1.4 (2026-12-01): Island chip and screenshots in "Make it yours", a Tab groups card, 12 new items in the feature list, the 1.4 news pill. Island/groups shots are 1280x820 and are shown with object-fit: cover.
- Website refreshed for Seek 1.5 (2026-12-15): "New" pill now says 1.5 (AI agents), two new items at the top of
  the feature list (agents' own space, passwords in popups/frames), "As of December 2026". The pill has
  `data-v="1.5"`: if a newer minor version (1.6...) is released before the page is edited, app.js shows that
  release's own headline (from the X.Y.0 notes) and links to it, so it can't go stale. Version and size were
  already live from GitHub's API. Still update the pill by hand for each minor release.
- Website benchmark (2026-12-02): site/results.json now holds the 3-run test of 2026-12-01 (Seek 1.3.0, Chrome, Brave, Firefox, Opera); numa approved showing Opera. Chrome's run 1 is left out (pages never loaded), so Chrome = median of runs 2-3. The raw output is on numa's PC in "C:\Users\numah\seek browser\bench-2026-12-01\". bench/ in git still holds the older reviewed run. Uninstalling Opera/Brave/Firefox was blocked by the PC's auto-mode; numa was asked to do it by hand (keep Chrome).

## Measurements (owner's PC)
- One YouTube tab: ~640 MB total (YouTube ~280 MB, GPU ~290 MB, Seek app ~25 MB, WebView2 browser ~48 MB).
- 5 sites (Wikipedia, Reddit, GitHub, The Verge, YouTube): 1.19 GB right after, 1.21 GB
  after 4 min (GPU 400→510 MB). Tabs hadn't hit the 5-min suspend yet.
- 1.2 (bench/perf.ps1, 10 sites): empty 205 MB; 10 tabs ~1.7 GB; after 6 min (frozen) ~1.6 GB;
  with 9 of 10 asleep 1.05 GB. Idle CPU with 10 tabs ~3 % of one core, Seek's own interface ~0 %.

## Built but not yet confirmed by the owner
- Everything in the list above (owner hasn't tried it yet).
- Spaces, split view, reader, PiP, element hiding, per-site CSS.
- Everything new in 1.3, 1.4 and 1.4.1 (see the sections at the top).
