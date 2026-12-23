#!/usr/bin/env bash
# From a checkout in the pinned test shell. No login compositor required.
set -euo pipefail
export SES_FONT="$SES_TEST_TEXT" SES_CJK_FONT="$SES_TEST_CJK" SES_ICON_FONT="$SES_TEST_SYMBOLS"
cargo fetch --locked
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo build --locked --examples --bin ses
bash scripts/with-test-fonts.sh cargo test --locked --workspace
python3 scripts/check-docs.py --binary target/debug/ses
python3 scripts/config-reference.py --binary target/debug/ses
python3 scripts/declarative-examples.py --binary target/debug/ses
python3 scripts/check-palettes.py --binary target/debug/ses
python3 scripts/wiki.py check
python3 scripts/test-wiki.py
python3 scripts/dependencies.py | diff -u manual/development/dependencies.md -
for file in example.toml examples/*.toml examples/configs/*.toml; do
    target/debug/ses check-config --config "$file"
done
niri validate -c examples/compositors/niri.kdl
bash scripts/with-test-fonts.sh bash scripts/check-visual.sh "${1:-target/debug/ses}"
