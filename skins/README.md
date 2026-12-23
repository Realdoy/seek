# Skins for Seek

This folder is Seek's skin marketplace. Seek shows it under **Settings › Appearance › Skins**, where one click puts a skin on and one takes it off. On the web: <https://realdoy.github.io/seek/skins.html>.

## Share yours
1. In Seek, make it look the way you like (Settings › Appearance), then **Skins › Make one**.
2. Under **Yours**, choose **⋯ › Share in the marketplace**. GitHub opens with everything filled in. You need a free GitHub account.
3. If your skin has a picture, drag it from your Downloads folder into the form. Send it.

It's checked at once, someone from Seek has a look, and then everyone can get it. By sharing, you say that you made it (picture included) and that anyone may use it for free.

## What a skin can do
Only what [rules.json](rules.json) lists: colours, shapes, sizes, one picture for the new tab. It holds no code and no links, and it can't
hide the address or touch your tabs, passwords or other settings. GitHub checks that when a skin comes in, and Seek checks it again on your PC.

Something wrong with a skin? In Seek: **⋯ › Report this skin**, or open an issue here.

## For the owner
- A new skin arrives as an issue called "Skin: …". Look at the picture and the words, then add the label **approved**: it goes live by itself within minutes.
- To take one out, add the label **removed** to the same issue.
- Not wanted: just close the issue.

Behind it: `.github/workflows/skins.yml`, `tools/skins/market.py` (tests: `tools/skins/test_market.py`). Seek's own skins and their
pictures are drawn by `tools/skins/make_starters.js`. `index.json` is written by `market.py index`; don't edit it by hand.
