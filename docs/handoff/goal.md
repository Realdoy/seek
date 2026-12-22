# Goal

The owner wants their own browser for their **Windows PC**, to use as their **main
browser** instead of Chrome. It's modelled on Search (searchbrowser.app), a minimalist
Mac browser with a column of tabs.

In their words (paraphrased from chat):
- "I want the least amount of storage and least amount of RAM used, but minimalist UI,
  also I'd love an import from Chrome."
- After the first build: "this is nothing like the Search browser... make it better!!!
  Add all the features Search has. I'd like some more customisation. Right now even
  Chrome is better."
- "Add a settings page, and an import from Google/Chrome etc. I wanna use it as a MAIN browser."
- Later: save credit cards, see/edit/delete saved passwords, shortcut tiles on the new
  tab page like Chrome's, set as default browser easily, a shortcut to Claude, and a
  Claude plugin for Seek (both a Claude panel inside Seek and a plugin that lets the
  Claude app control Seek).
- Mobile was dropped. Windows first; Linux and the Mac since 2026-12-22 (linux-mac.md).

## Priorities
1. Low RAM and disk (targets: installer < 10 MB, < 100 MB at rest, < 600 MB with 19 of 20
   heavy tabs asleep).
2. Polished, minimal UI that beats Chrome on feel.
3. Search's features + customisation.
4. Everything a main browser needs (import, passwords, cards, default browser, history,
   bookmarks).
