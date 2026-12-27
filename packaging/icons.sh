#!/usr/bin/env bash
# Regenerate every app icon from assets/app-icon/photocraft.svg (the canonical master) and, for 48 px and
# below, photocraft-compact.svg (the same fox with fewer, larger shapes).
#
# Needs: resvg (brew install resvg / cargo install resvg). On macOS, iconutil also writes the
# .icns. The outputs are committed, so packaging never needs these tools.
#
#   packaging/icons.sh
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIR="$ROOT/assets/app-icon"
SVG="$DIR/photocraft.svg"
COMPACT="$DIR/photocraft-compact.svg"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

command -v resvg >/dev/null || { echo "error: resvg not found (brew install resvg)" >&2; exit 1; }

# The artwork fills a 512-unit square with no background. macOS icons pad it to Apple's 824/1024
# body grid (transparent margin). Windows and Linux use the whole square.
grep -q 'viewBox="0 0 512 512"' "$SVG" || { echo "error: expected viewBox=\"0 0 512 512\" in $SVG" >&2; exit 1; }
MAC="$TMP/mac.svg"
sed 's/viewBox="0 0 512 512"/viewBox="-62 -62 636 636"/' "$SVG" >"$MAC"

render() { resvg -w "$2" -h "$2" "$1" "$3" </dev/null; }
# The artwork to draw at $1 px.
art() { if (($1 <= 48)); then echo "$COMPACT"; else echo "$SVG"; fi; }

render "$MAC" 1024 "$DIR/photocraft-1024.png"
# The Windows window icon: eframe scales it down to the title-bar and taskbar sizes.
render "$COMPACT" 256 "$DIR/photocraft-compact.png"

# Linux hicolor theme.
for s in 16 24 32 48 64 128 256 512; do
  mkdir -p "$DIR/hicolor/${s}x${s}/apps"
  render "$(art "$s")" "$s" "$DIR/hicolor/${s}x${s}/apps/ai.storyteller.photocraft.png"
done
mkdir -p "$DIR/hicolor/scalable/apps"
# QtSvg drops a path whose data is over roughly 250 KB. The traced -small.svg is one 319 KB ink
# path and renders as a flat silhouette in Qt-based launchers, so the scalable icon wraps the
# 512 px render instead. photocraft-small.svg stays as the source for the macOS DMG background.
png="$DIR/hicolor/512x512/apps/ai.storyteller.photocraft.png"
b64="$(base64 <"$png" | tr -d '\n')"
# Qt 5.15's QtSvg reads xlink:href on <image>; newer renderers read href. Keep both.
printf '<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 512 512"><image width="512" height="512" href="data:image/png;base64,%s" xlink:href="data:image/png;base64,%s"/></svg>\n' "$b64" "$b64" \
  >"$DIR/hicolor/scalable/apps/ai.storyteller.photocraft.svg"

# Windows .ico.
ICO_PNGS=()
for s in 16 20 24 32 40 48 64 128 256; do
  render "$(art "$s")" "$s" "$TMP/ico-$s.png"
  ICO_PNGS+=("$TMP/ico-$s.png")
done
(cd "$ROOT" && cargo run -q -p xtask -- ico "$DIR/photocraft.ico" "${ICO_PNGS[@]}")

# Windows file type icons: a page with the compact fox, drawn for each size up to 48 px (page-*.svg, without
# a label, is every type's version up to 24 px), and the full fox above.
DOCS="$DIR/documents"
for kind in document psd image; do
  DOC_PNGS=()
  for s in 16 20 24 32 40 48 64 128 256; do
    if ((s <= 24)); then svg="page-$s"; elif ((s <= 48)); then svg="$kind-$s"; else svg="$kind-256"; fi
    render "$DOCS/$svg.svg" "$s" "$TMP/$kind-$s.png"
    DOC_PNGS+=("$TMP/$kind-$s.png")
  done
  (cd "$ROOT" && cargo run -q -p xtask -- ico "$DOCS/$kind.ico" "${DOC_PNGS[@]}")
done

# macOS .icns.
if command -v iconutil >/dev/null; then
  SET="$TMP/photocraft.iconset"
  mkdir -p "$SET"
  for s in 16 32 128 256 512; do
    render "$MAC" "$s" "$SET/icon_${s}x${s}.png"
    render "$MAC" $((s * 2)) "$SET/icon_${s}x${s}@2x.png"
  done
  iconutil -c icns -o "$DIR/photocraft.icns" "$SET"
else
  echo "warning: iconutil not found (macOS only); photocraft.icns not regenerated" >&2
fi
echo "icons written to $DIR"
