#!/usr/bin/env bash
# Resolve installed fonts by content for the optional exact-pixel reference run.
# This command never installs fonts or changes the user's Fontconfig files.
set -euo pipefail
if [ "$#" -eq 0 ]; then
    printf 'Usage: bash scripts/with-test-fonts.sh COMMAND [ARGS...]\n' >&2
    exit 2
fi

choose_font() {
    local key=$1 name=$2 family=$3 hash=$4 path
    local -a candidates=()
    if [[ -n ${!key:-} ]]; then
        candidates=("${!key}")
    else
        mapfile -t candidates < <(fc-list -f '%{file}\n' "$family" | sort -u)
    fi
    for path in "${candidates[@]}"; do
        [[ -f $path && ( -n ${!key:-} || ${path##*/} == "$name" ) ]] || continue
        if [[ $(sha256sum < "$path") == "$hash  -" ]]; then
            export "$key=$path"
            return 0
        fi
    done
    printf 'Pixel tests need %s (%s) on your system. Set %s to its file.\n' "$name" "$hash" "$key" >&2
    return 1
}

# Prefer the three files supplied by the flake before consulting host fonts.
: "${SES_FONT:=${SES_TEST_TEXT:-}}"
: "${SES_ICON_FONT:=${SES_TEST_SYMBOLS:-}}"
: "${SES_CJK_FONT:=${SES_TEST_CJK:-}}"
choose_font SES_FONT JetBrainsMono-Regular.ttf 'JetBrains Mono' \
    c5d0ee74c4e0d7705e4c5790b477e2d336e39d390dc379588f5a2b929bc56c66
choose_font SES_ICON_FONT JetBrainsMonoNerdFont-Regular.ttf 'JetBrainsMono Nerd Font' \
    1767e08e6b207eb57c114e833b817e26c6a7625bbcf474e3b4dd0f73c10e5bdc
choose_font SES_CJK_FONT NotoSansCJK-VF.otf.ttc 'Noto Sans CJK SC' \
    d3d8256cdec8dbcb3552284bc6b20c734dd60c2ee9df83b5758e34807c4bac32
# The checked-in calendar fixtures include localized weekday labels.
export LC_ALL=C.UTF-8 SES_VERIFY_GOLDENS=1
exec "$@"
