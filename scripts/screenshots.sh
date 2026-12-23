#!/usr/bin/env bash
set -euo pipefail

# The reference PNGs are never inputs to SES. All scenes use the same shaper,
# geometry, focus targets and rasterizer as the native daemon.
binary=${1:-target/release/ses}
dest=${2:-renders/screenshots}
mkdir -p "$dest"/{review,panels,variants}
"$binary" render review --out "$dest/review"
"$binary" render all --out "$dest/panels"
for panel in hub network nearby; do
    for scale in 1.25 2; do
        "$binary" render "$panel" --scale "$scale" --out "$dest/variants/$panel-${scale}x.png"
    done
    "$binary" render "$panel" --no-icons --out "$dest/variants/$panel-labels.png"
done
"$binary" render hub --width 480 --height 700 --out "$dest/variants/hub-stacked.png"
"$binary" render audio --width 280 --height 360 --out "$dest/variants/audio-narrow.png"
"$binary" render control-center --width 420 --height 520 --out "$dest/variants/overflow.png"
"$binary" render nearby --config examples/nearby.toml --out "$dest/variants/nearby-bar.png"
