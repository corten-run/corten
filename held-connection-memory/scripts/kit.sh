#!/usr/bin/env bash
# kit.sh: the Request Cost kit, base against head, run in the kit's image (valgrind 3.24.0,
# Node 26.13.1, rustc 1.100.1) with no network. KIT is a checkout of the head (its kit is used),
# PROBES holds the probes `build.sh` made, OUT receives every reading.
# Env: KIT PROBES OUT BASE HEAD PREV.
set -uo pipefail
export REQUEST_COST_NATIVE=1
cd "$KIT"
mkdir -p "$OUT"
declare -A name=([$BASE]=base [$HEAD]=head)
cases=get,unstaged,pipeline,text,close,switch,reset-own,stalled-offer-own
for c in $BASE $HEAD; do
  n=${name[$c]}
  node bench/request-cost/count.mjs "$PROBES/bin/$c" --cpu 3 --answers "$OUT/answers-$n" --cases $cases > "$OUT/answers-$n.log" 2>&1 || echo "ANSWERS FAILED $n"
done
diff -r "$OUT/answers-base" "$OUT/answers-head" > "$OUT/answers-diff.txt" && echo "answers: base and head the same"
# Two sessions of three windows a build, the builds' order alternating.
for s in 1 2; do
  order="$BASE $HEAD"; [[ $s == 2 ]] && order="$HEAD $BASE"
  for c in $order; do
    n=${name[$c]}
    node bench/request-cost/count.mjs "$PROBES/bin/$c" --cpu 3 --cases $cases --json > "$OUT/count-$n-s$s.jsonl" 2> "$OUT/count-$n-s$s.err" || echo "COUNT FAILED $n $s"
    node bench/request-cost/count.mjs "$PROBES/bin/$c" --cpu 3 --depth 16 --cases pipeline,get,unstaged,text --json > "$OUT/count16-$n-s$s.jsonl" 2> "$OUT/count16-$n-s$s.err" || echo "COUNT16 FAILED $n $s"
  done
done
for c in $BASE $HEAD; do
  n=${name[$c]}
  node bench/request-cost/count.mjs "$PROBES/bin/$c" --cpu 3 --allocations --cases $cases --json > "$OUT/alloc-$n.jsonl" 2> "$OUT/alloc-$n.err" || echo "ALLOC FAILED $n"
done
for rep in 1 2 3; do
  order="$BASE $HEAD"; (( rep % 2 == 0 )) && order="$HEAD $BASE"
  for c in $order; do
    n=${name[$c]}
    for args in "" "--case get-browser --requests 3" "--silent" "--case get"; do
      node bench/request-cost/idle.mjs "$PROBES/bin/$c" --cpu 3 --allocator --json $args >> "$OUT/idle-$n.jsonl" 2>> "$OUT/idle-$n.err" || echo "IDLE FAILED $n $rep $args"
    done
  done
done
# The close case's profiles are taken by profiles.sh.
echo KITDONE
