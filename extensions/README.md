# Seek's extension store

This folder is the store in Seek: **Settings › Extensions › Store**. Two sorts of extensions stand in it:

- **Made by Seek**: small ones without ads or tracking. Their whole code is here, in `<name>/files/`.
- **From the Chrome Web Store**: only the name, a line and the picture are here. Seek gets the extension itself from Google, signed, and checks that signature.

Before anything is added, Seek shows what it may do and asks you. The names and pictures of the others belong to their makers. They didn't ask to be listed and don't work with Seek.

## Suggest one
Use the form [Suggest an extension](https://github.com/Realdoy/seek/issues/new?template=extension.yml). It has to be in the Chrome Web Store.

## You made one for Seek?
Open a pull request with a folder like the ones here: `extension.json` and `files/` with `manifest.json` (version 3) and `icon.png` (128 x 128).
[rules.json](rules.json) says what it may ask for and how big it may be. Then run `python3 tools/extensions/shop.py index`. All of its code is read before it goes in.

## For the owner
- A suggestion arrives as an issue called "Extension: …", with an answer that says what the extension asks for. Well known, many users, good reviews? Add the label **approved**: it is in the store within minutes.
- To take one out, add the label **removed** to the same issue. Not wanted: just close the issue.
- A pull request brings code that runs in people's browsers. Let Claude read all of it before you accept it.

Behind it: `tools/extensions/shop.py` (tests: `tools/extensions/test_shop.py`), `.github/workflows/extensions.yml`, `src-tauri/src/shop.rs`, `ui/store.js`.
`index.json` is written by `shop.py index`; don't edit it by hand. A new version of a Seek-made one: raise `version` in its manifest and run `shop.py index`. Pictures: `make_icons.js`.
