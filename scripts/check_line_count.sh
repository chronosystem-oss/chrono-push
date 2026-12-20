#!/bin/sh
#
# chrono-push
# check_line_count.sh
#
# Created by Kimiharu Miyakoshi on 2026/12/20.
# Copyright © 2003-2026 Chronosystem Co., Ltd.
# SPDX-License-Identifier: MIT OR Apache-2.0
#

# Fails when a .rs file has more than LIMIT lines. A bigger file is split by feature or use case;
# the only way past the gate is a line in scripts/line-count-exceptions.txt with a reason, and the
# number there can only go down (a file under the limit has to leave the list).
set -eu

cd "$(dirname "$0")/.."

LIMIT=400
EXCEPTIONS=scripts/line-count-exceptions.txt

failed=0
fail() {
  printf 'line count: %s\n' "$*" >&2
  failed=1
}

# An exception line is "<path> <recorded lines> <reason>"; blank lines and # comments are skipped.
recorded_for() {
  awk -v path="$1" '$1 == path { print $2; found = 1 } END { exit !found }' "$EXCEPTIONS" 2>/dev/null || true
}

for file in $(git ls-files --cached --others --exclude-standard '*.rs'); do
  [ -f "$file" ] || continue
  lines=$(wc -l <"$file" | tr -d ' ')
  recorded=$(recorded_for "$file")
  if [ -z "$recorded" ]; then
    [ "$lines" -le "$LIMIT" ] || fail "$file has $lines lines (limit $LIMIT): split it, or list it in $EXCEPTIONS with a reason"
  elif [ "$lines" -le "$LIMIT" ]; then
    fail "$file has $lines lines, under the limit: remove it from $EXCEPTIONS"
  elif [ "$lines" -gt "$recorded" ]; then
    fail "$file grew to $lines lines (listed at $recorded): exceptions only get smaller"
  elif [ "$lines" -lt "$recorded" ]; then
    fail "$file shrank to $lines lines: lower the number in $EXCEPTIONS from $recorded"
  fi
done

if [ -f "$EXCEPTIONS" ]; then
  awk '!/^#/ && NF { print $1 }' "$EXCEPTIONS" | while read -r path; do
    [ -f "$path" ] || { printf 'line count: %s is listed in %s but does not exist\n' "$path" "$EXCEPTIONS" >&2; exit 1; }
  done || failed=1
fi

[ "$failed" -eq 0 ] || exit 1
printf 'line count: every .rs file is within %s lines\n' "$LIMIT"
