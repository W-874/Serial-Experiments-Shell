#!/usr/bin/env bash
# Deterministic, isolated SES renders. No screenshots of a user's desktop.
set -euo pipefail
binary=${1:-target/debug/ses}
out=${2:-renders/themes}
mkdir -p "$out"
config=$(mktemp)
trap 'rm -f "$config"' EXIT
presets=$("$binary" theme list)
while IFS= read -r preset; do
    [[ "$preset" =~ ^[a-z0-9-]+$ ]]
    printf '[theme]\npreset = "%s"\n[modules]\nnotifications = true\n' "$preset" >"$config"
    "$binary" render hub --width 960 --height 352 --config "$config" --out "$out/$preset.png"
done <<< "$presets"
