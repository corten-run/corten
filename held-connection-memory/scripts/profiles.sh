#!/usr/bin/env bash
# profiles.sh: the close case's callgrind files, two windows each, for base, the head before this
# round's fix (PREV) and the head, kept with each counted dump's self cost by function.
# Env: KIT PROBES OUT BASE PREV HEAD (OUT is the directory the profiles go in).
set -uo pipefail
export REQUEST_COST_NATIVE=1
here=$(cd "$(dirname "$0")" && pwd)
declare -A pname=([$BASE]=base [$PREV]=prev [$HEAD]=head)
for c in $BASE $PREV $HEAD; do
  n=${pname[$c]}
  rm -rf "$OUT/$n"
  node "$here/profile.mjs" "$KIT" "$PROBES/bin/$c" close 2 "$OUT/$n" > "$OUT/$n.jsonl" 2> "$OUT/$n.err" || echo "PROFILE FAILED $n"
done
for f in "$OUT"/*/run-*/callgrind.2-*; do
  case $f in *.annotate) continue ;; esac
  callgrind_annotate --inclusive=no --threshold=100 --show-percs=no "$f" > "$f.annotate" 2>&1 || echo "ANNOTATE FAILED $f"
done
echo PROFILESDONE
