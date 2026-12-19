#!/bin/bash
# cg-in.sh <merge checkout> <dir> <cpu> <case>: the kit's count of one case, three runs a build
# (base, head, alternated by build), keeping every run's counted-window callgrind dumps (one a
# thread) under <dir>/cg/<side>/run-<n>/.
set -u
m=$1; d=$2; cpu=$3; c=$4
cd "$m/bench/request-cost" || exit 1
sed 's/rmSync(scratch, { recursive: true, force: true });/console.error("SCRATCH " + scratch);/' count.mjs > keep-count.mjs
export TMPDIR="$d/cgtmp"; mkdir -p "$TMPDIR"
for side in base head; do
  bin="$d/rc/bin/$(cat "$d/rc/$side/commit")"
  o="$d/cg/$side"; mkdir -p "$o"
  node keep-count.mjs "$bin" --cases "$c" --reps 3 --cpu "$cpu" > "$o/count.txt" 2> "$o/count.err"
  echo "exit $?" >> "$o/count.txt"
  s=$(sed -n 's/^SCRATCH //p' "$o/count.err")
  n=0
  for r in $(ls -d "$s"/run-* | sort); do
    n=$((n+1)); mkdir -p "$o/run-$n"; cp "$r"/callgrind.2-* "$o/run-$n/"
  done
  rm -rf "$s"
done
rm -f keep-count.mjs
echo "$(date -u +%H:%M:%S) CG DONE" >> "$d/progress"