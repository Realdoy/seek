# Interface tests (click outside to close)

Seek's real `ui/` in Chromium, with a stand-in for the app (`stub.js`). No Windows needed; they don't
test the Rust side or real web pages. Needs Node with `playwright` and its Chromium.

    node tools/ui-tests/layouts.js    # every layout, two window sizes
    node tools/ui-tests/children.js   # menus, dialogs, unsaved forms, focus, command bar
    node tools/ui-tests/bars.js       # top bar and hidden toolbar
    node tools/ui-tests/dragtabs.js   # dragging tabs: onto another one makes a group, edges and gaps move (SHOTS=<folder>)
    node tools/ui-tests/downloads.js  # the Downloads button is always there, in every layout and the dock (SHOTS=<folder>)
    node tools/ui-tests/volume.js     # each tab's own volume: slider, wheel, and what a page plays (SHOTS=<folder>)
    node tools/ui-tests/watch.js      # watching an AI agent: its cursor on pages and over tabs (SHOTS=<folder>)
    node tools/ui-tests/full.js       # full screen (F11): the key everywhere, what tucks away
    node tools/ui-tests/welcome.js    # the welcome tour: Next does what's ticked, Safari's file
    node tools/ui-tests/passwords.js  # the "Save password?" card, and what a sign-in page tells Seek
    node tools/ui-tests/vault.js      # connecting your own Vaultwarden in Settings, its logins (SHOTS=<folder>)
    node tools/ui-tests/glass.js      # Liquid Glass over a page and the new tab (SHOTS=<folder> saves pictures)
    node tools/ui-tests/boxes.js      # what websites ask, the print window, pages that don't open (SHOTS=<folder>)
    node tools/ui-tests/skins.js      # Settings > Skins, and every skin in skins/ on the new tab (SHOTS=<folder> saves pictures)
    node tools/ui-tests/holiday.js    # the Christmas and New Year looks, day by day (SHOTS=<folder> saves pictures)
    node tools/ui-tests/edit.js       # edit mode: drag, resize, undo, made-up arrangements (SHOTS=<folder>)
    node tools/ui-tests/leaks.js      # opening and closing everything leaves nothing in memory
    node tools/ui-tests/pagelook.js   # the right-click menu, link preview and find box on pages
    node tools/ui-tests/pwmenu.js     # Bitwarden's menu next to what Seek draws on pages: no warning
    node tools/ui-tests/guards.js     # what a web page could try on the interface
    node tools/ui-tests/ytads.js      # YouTube ads: taken out of its answers, nothing YouTube's own checks notice
    node tools/ui-tests/news.js       # what's new: the cards around an update, Settings > About (SHOTS=<folder>)
    node tools/ui-tests/reopen.js     # starting up: the tabs come back while the interface asks for them
    node tools/ui-tests/taskbar.js    # websites in the Windows taskbar: the menu, the icons (SHOTS=<folder>)
    node tools/ui-tests/settings.js   # Settings: pages, their tabs, folded rows, search (SHOTS=<folder>)
    node tools/ui-tests/store.js      # Seek's own extension store (SHOTS=<folder>)
    node tools/ui-tests/extensions.js # the puzzle, pinned extensions, the card on the Chrome Web Store, Settings (SHOTS=<folder>)
