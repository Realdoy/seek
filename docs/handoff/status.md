# Status

_Last updated: 2026-11-29_

## Works on the owner's PC (tested)
- Builds with no changes needed beyond the rustls fix; seek.exe 7.1 MB.
- Window, column, new tab page, opening sites, session restore after a normal close,
  history import, filter list download.

## Measurements (owner's PC)
- One YouTube tab: ~640 MB total (YouTube ~280 MB, GPU ~290 MB, Seek app ~25 MB, WebView2 browser ~48 MB).
- 5 sites (Wikipedia, Reddit, GitHub, The Verge, YouTube): 1.19 GB right after, 1.21 GB
  after 4 min (GPU 400→510 MB). Tabs hadn't hit the 5-min suspend yet.
- Sleep/suspend savings not yet measured on the real PC.

## Built but not yet confirmed by the owner
- Password import + autofill (owner said there's no way to see/use passwords → passwords page in progress).
- Spaces, split view, reader, PiP, element hiding, per-site CSS.
