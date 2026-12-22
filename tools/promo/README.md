# Seek promo videos (YouTube)

Made for the owner's channel (@Amun04). Not part of the browser build.

- `short.py`: draws Short #1 ("This browser is only 9 MB", 1080x1920, 30 s, silent)
  from `art/` (brand logo PNGs rendered from `assets/logo/brand/*.svg`) and `assets/shots/`.
  `python tools/promo/short.py render out.mp4` (Pillow + ffmpeg).
- On the owner's PC everything lives in `C:\Users\numah\Videos\Seek YouTube\`
  (music, recordings, FilmCraft projects, exports). Music only from the YouTube Audio Library.
- Editing and export: FilmCraft (`C:\Program Files\ArtCraft\FilmCraft\filmcraft-cli.exe`, headless;
  export preset "YouTube Shorts 1080×1920").
- Recordings use a throwaway Seek profile (`SEEK_DATA_DIR`), never the owner's own browser.
