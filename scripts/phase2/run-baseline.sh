#!/usr/bin/env bash
# Run from the f44dc07 worktree inside its .#test shell. Keep working paths
# relative so that neither an account name nor an absolute path enters metadata.
set -euo pipefail
test "$(git rev-parse --short=7 HEAD)" = f44dc07
unset SES_FONT SES_CJK_FONT SES_ICON_FONT SES_VERIFY_GOLDENS
dest=${1:-../perf}
round=${2:-all}
here=$(cd -- "$(dirname -- "$0")" && pwd)
mkdir -p "$dest"
for n in 1 2 3; do
    [[ $round == all || $round == "$n" ]] || continue
    for batch in bar hub outputs; do
        dir="$dest/raw/$n-$batch"
        if [[ -f "$dir/complete" ]]; then
            echo "Retaining $n $batch"
            continue
        fi
        if [[ -e $dir ]]; then
            echo "Incomplete $dir. Save it separately before retrying." >&2
            exit 1
        fi
        python3 "$here/baseline.py" --binary target/release/ses --out "$dest/raw" --round "$n" --batch "$batch"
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
