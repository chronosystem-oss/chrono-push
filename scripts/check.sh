#!/bin/sh
#
# chrono-push
# check.sh
#
# Created by Kimiharu Miyakoshi on 2026/12/18.
# Copyright © 2003-2026 Chronosystem Co., Ltd.
# SPDX-License-Identifier: MIT OR Apache-2.0
#

# The full local gate, run before push (lefthook pre-push). GitHub Actions are not used.
set -eu

cd "$(dirname "$0")/.."

step() { printf '\n== %s\n' "$*"; }

step "signature headers"
# The checker is a byte-identical copy shared across repositories and keeps the header of its origin
git ls-files | grep -vx 'scripts/check_source_signatures.py' |
  xargs python3 scripts/check_source_signatures.py --product chrono-push --license 'MIT OR Apache-2.0'

step "line count (.rs files)"
scripts/check_line_count.sh

step "publish check (secrets, private paths and words, AI attribution)"
scripts/check_publish.sh

step "cargo fmt --check"
cargo fmt --all --check

step "cargo clippy (warnings are errors)"
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo clippy --locked --lib --no-default-features --features webpush -- -D warnings
cargo clippy --locked --lib --no-default-features --features apns -- -D warnings
cargo clippy --locked --lib --no-default-features --features fcm -- -D warnings

step "cargo test"
cargo test --locked --all-features

step "cargo doc (missing docs are errors)"
RUSTDOCFLAGS='-D warnings' cargo doc --locked --no-deps --all-features

step "cargo deny check"
cargo deny check

printf '\nall checks passed\n'
