#!/bin/sh
# Installs Seek on a Mac:   curl -fsSL https://realdoy.github.io/seek/mac.sh | sh
#
# It downloads the newest Seek from its GitHub releases, checks that it is whole,
# puts it in Applications and opens it. macOS shows its "could not verify"
# warning only for files a browser downloaded, so there is none this way. Seek
# is still not checked by Apple (that costs Apple's yearly fee).
# No admin password, and nothing else is changed.
set -eu
LIST="${SEEK_LIST:-https://github.com/Realdoy/seek/releases/latest/download/latest.json}"
stop() { echo "Seek wasn't installed: $1" >&2; exit 1; }

main() {
  [ "$(uname -s)" = Darwin ] || stop "this is for Macs."
  [ "$(sw_vers -productVersion | cut -d. -f1)" -ge 14 ] || stop "it needs macOS 14 or newer."
  work=$(mktemp -d)
  trap 'rm -rf "$work"' EXIT

  echo "Downloading Seek..."
  curl -fsSL "$LIST" -o "$work/latest.json" || stop "the download list can't be reached."
  url=$(plutil -extract platforms.darwin-aarch64.url raw -o - "$work/latest.json") || stop "there is no Mac version in the list."
  case "$url" in
    https://github.com/Realdoy/seek/releases/download/*) ;;
    *) stop "the list names another place than Seek's own." ;;
  esac
  curl -fL --progress-bar "$url" -o "$work/seek.tar.gz" || stop "the download broke off."
  mkdir "$work/new"
  tar -xzf "$work/seek.tar.gz" -C "$work/new" || stop "the download is damaged."
  app="$work/new/Seek.app"
  codesign --verify --deep --strict "$app" 2>/dev/null || stop "the download is damaged."
  [ "$(plutil -extract CFBundleIdentifier raw -o - "$app/Contents/Info.plist")" = app.seek.browser ] || stop "that isn't Seek."

  to=/Applications
  [ -w "$to" ] || { to="$HOME/Applications"; mkdir -p "$to"; }
  if pgrep -f "^$to/Seek.app/Contents/MacOS/seek" >/dev/null; then stop "Seek is open. Quit it (Command+Q) and try again."; fi
  # The old one only goes once the new one is there.
  if [ -e "$to/Seek.app" ]; then mv "$to/Seek.app" "$work/old.app"; fi
  if ! mv "$app" "$to/Seek.app"; then
    rm -rf "$to/Seek.app"
    if [ -e "$work/old.app" ]; then mv "$work/old.app" "$to/Seek.app"; fi
    stop "it can't be put in $to."
  fi
  echo "Seek is in $to. Opening it."
  open "$to/Seek.app"
}

# At the very end: half a script, from a download that broke off, does nothing.
main
