#!/usr/bin/env bash
# Private integration checks only. Never start a benchmark, use the login
# compositor, call a host service to change state, or manage another shell.
set -euo pipefail
cd "$(dirname "$0")/.."
if (( $# > 2 )); then
    printf 'Usage: bash scripts/test-native.sh [SES_BINARY [SCREENSHOT_DIR]]\n' >&2
    exit 2
fi
binary=${1:-target/release/ses}
shots=${2:-}
export PYTHONDONTWRITEBYTECODE=1
for file in "$binary" target/debug/examples/{test-seat,test-ime}; do
    if [[ ! -x $file ]]; then
        printf 'Missing %s. Build SES and run cargo build --locked --examples.\n' "$file" >&2
        exit 2
    fi
done
: "${SES_TEST_MPRIS_PLUGIN:?Run from nix develop .#test}"
[[ -f $SES_TEST_MPRIS_PLUGIN ]]
failures=()
passed=0
run_suite() {
    local stage=$1 name=$2
    local -a args=(--binary "$binary")
    local script="scripts/$stage/test_${name}.py"
    if [[ $name == daily-niri ]]; then
        script="scripts/$stage/test_daily.py"
        args+=(--nested)
    fi
    case "$name" in
        agents|network_details|disconnect|lifecycle|desktop|service_scope|tray_scope|observe|keys|bindings|focus) ;;
        *) if [[ -n $shots ]]; then args+=(--shots "$shots/$name"); fi ;;
    esac
    printf '\n--- %s / %s ---\n' "$stage" "$name"
    if python3 -u "$script" "${args[@]}"; then
        passed=$((passed + 1))
    else
        failures+=("$stage/$name")
    fi
}
for name in power profiles audio media radios agents network_details disconnect bluetooth_details bluetooth_pairing lifecycle; do
    run_suite devices "$name"
done
for name in declarative desktop service_scope tray_scope observe panels keys session focus notifications tray launcher ime clipboard wallpaper osd daily daily-niri bindings; do
    run_suite desktop "$name"
done
printf '\n%d private integration suites passed.\n' "$passed"
if (( ${#failures[@]} )); then
    printf 'Failed: %s\n' "${failures[*]}" >&2
    exit 1
fi
