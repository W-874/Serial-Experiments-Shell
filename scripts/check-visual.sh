#!/usr/bin/env bash
set -euo pipefail
# Keep localized weekday labels deterministic across build hosts.
export LC_ALL=C.UTF-8
binary=${1:-target/release/ses}
ref=tests/fixtures/screenshots
if (( $# > 1 )); then
    # Retain candidates on success or failure. Never write into a previous run.
    mkdir -- "$2"
    dest=$(realpath -- "$2")
    printf 'Keeping captures in %s\n' "$dest"
else
    dest=$(mktemp -d)
    trap 'rm -rf "$dest"' EXIT
fi
# Foot is visible in the niri reference. Isolate its font choice and
# hinting as well as the three font files passed directly to SES.
export FONTCONFIG_FILE="$dest/fonts.conf"
cat >"$FONTCONFIG_FILE" <<XML
<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
<fontconfig>
  <dir>$(dirname "$SES_ICON_FONT")</dir>
  <dir>$(dirname "$SES_FONT")</dir>
  <dir>$(dirname "$SES_CJK_FONT")</dir>
  <cachedir prefix="xdg">fontconfig</cachedir>
  <alias><family>monospace</family><prefer><family>JetBrainsMono Nerd Font</family></prefer></alias>
  <match target="pattern">
    <edit name="hintstyle" mode="assign"><const>hintslight</const></edit>
    <edit name="antialias" mode="assign"><bool>true</bool></edit>
    <edit name="rgba" mode="assign"><const>none</const></edit>
    <edit name="lcdfilter" mode="assign"><const>lcddefault</const></edit>
  </match>
</fontconfig>
XML

bash scripts/screenshots.sh "$binary" "$dest/offline"
python3 scripts/test-wayland.py --binary "$binary" --shots "$dest/wayland"
bash scripts/theme-gallery.sh "$binary" "$dest/themes"
diff -qr assets/screenshots/themes "$dest/themes"
python3 scripts/review.py --rendered "$dest/offline/review" --panels "$dest/offline/panels" \
    --native "$dest/wayland" --goldens "$ref" > "$dest/geometry.csv"
cmp "$ref/geometry.csv" "$dest/geometry.csv"
