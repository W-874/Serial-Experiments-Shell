#!/usr/bin/env bash
# Phase 2 deterministic matrix. Same durations and grouping as f44dc07.
set -euo pipefail
unset SES_FONT SES_CJK_FONT SES_ICON_FONT SES_VERIFY_GOLDENS
dest=${1:-renders/phase2/mock}
round=${2:-all}
test -x target/release/ses
git diff --exit-code HEAD -- src crates Cargo.toml Cargo.lock scripts
mkdir -p "$dest"
for n in 1 2 3; do
    [[ $round == all || $round == "$n" ]] || continue
    for batch in bar hub outputs; do
        dir="$dest/raw/$n-$batch"
        [[ -f "$dir/complete" ]] && continue
        if [[ -e "$dir" ]]; then
            echo "Save interrupted $dir separately before retrying." >&2
            exit 1
        fi
        python3 scripts/bench.py --binary target/release/ses --out "$dest/raw" --round "$n" --batch "$batch"
        touch "$dir/complete"
    done
done
if [[ $round == all || $round == 1 ]]; then
    for item in startup startup-direct font-cost; do
        out="$dest/$item.jsonl"
        [[ -f $out ]] && continue
        args=()
        if [[ $item == startup-direct ]]; then
            args+=(--direct)
        fi
        python3 "scripts/${item%-direct}.py" --binary target/release/ses "${args[@]}" --out "$out.partial"
        mv "$out.partial" "$out"
    done
fi
if [[ -f "$dest/raw/3-outputs/complete" && -f "$dest/startup.jsonl" ]]; then
    python3 scripts/report.py --raw "$dest/raw" --startup "$dest/startup.jsonl" > "$dest/RESULTS.partial"
    mv "$dest/RESULTS.partial" "$dest/RESULTS.md"
    echo "Verified all three rounds"
fi
