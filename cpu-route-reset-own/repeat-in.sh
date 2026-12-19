#!/bin/bash
# repeat-in.sh <merge checkout> <dir> <cpu> <case>: three alternated base/head counts of one case.
set -u
m=$1; d=$2; cpu=$3; c=$4
cd "$m" || exit 1
for i in 1 2 3; do
  for side in base head; do
    bin="$d/rc/bin/$(cat "$d/rc/$side/commit")"
    echo "== round $i $side $(cat "$d/rc/$side/commit")" >> "$d/repeats.txt"
    node bench/request-cost/count.mjs "$bin" --cases "$c" --reps 3 --cpu "$cpu" >> "$d/repeats.txt" 2>&1
    echo "exit $?" >> "$d/repeats.txt"
  done
done
echo "$(date -u +%H:%M:%S) REPEATS DONE" >> "$d/progress"