#!/usr/bin/env bash
# timer-perwait: the kit's count of one case again, base and head alternated, after the full read.
# Not the kit's reading: a repeat to tell a build's cost from a window's.
set -u
cd "$S/rc-merge"
B=$S/rc-builds; out=$S/rc-out/repeat-connect-tunnel.txt
: > "$out"; : > "$out.err"
for i in 1 2 3 4 5; do
  for side in base head; do
    printf '%s %s %s ' "$(date -u +%T)" "$i" "$side" >> "$out"
    REQUEST_COST_NATIVE=1 REQUEST_COST_SOURCE_COMMIT=$(cat "$B/$side/commit") node bench/request-cost/count.mjs "$B/bin/$(cat "$B/$side/commit")" --cpu "$CPU" --cases connect-tunnel 2>> "$out.err" | grep "^connect-tunnel" | cut -c1-110 >> "$out"
  done
done
echo REPEATDONE >> "$out"