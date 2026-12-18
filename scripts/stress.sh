#!/bin/sh
#
# chrono-push
# stress.sh
#
# Created by Kimiharu Miyakoshi on 2026/12/18.
# Copyright © 2003-2026 Chronosystem Co., Ltd.
# SPDX-License-Identifier: MIT OR Apache-2.0
#

# Runs each load test in its own process under /usr/bin/time -l (macOS) or -v (Linux) and prints the peak memory.
# Offline only: no test opens a connection. Usage: scripts/stress.sh > docs/evidence/stress.log 2>&1
set -eu

cd "$(dirname "$0")/.."

# cargo prints "Executable tests/stress.rs (<path>)"; the path depends on the cargo version and the build-dir setting
bin=$(cargo test --locked --release --all-features --test stress --no-run 2>&1 |
  sed -n 's/^ *Executable tests\/stress.rs (\(.*\))$/\1/p')
[ -x "$bin" ] || { echo "stress test binary not found" >&2; exit 1; }

if [ "$(uname)" = Darwin ]; then
  timer="/usr/bin/time -l"
  peak='maximum resident set size'
else
  timer="/usr/bin/time -v"
  peak='Maximum resident set size'
fi

for name in $("$bin" --list --ignored 2>/dev/null | sed -n 's/^\(stress_[a-z0-9_]*\): test$/\1/p'); do
  printf '\n== %s\n' "$name"
  # shellcheck disable=SC2086
  $timer "$bin" --ignored --exact "$name" --nocapture --test-threads=1 2>&1 |
    grep -E "STRESS|test result|$peak" || true
done
