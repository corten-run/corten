#!/bin/bash
# sc.sh: the example probe's native syscalls on base and head under strace -f -c, for a run of
# 2,000 writes of 16 pipelined requests (32,000 requests) on one kept connection, three runs each.
D=~/corten-cpu-conn.OZixji; cd "$D"
mkdir -p sc1; mv sc-*.txt sc-*.log sc1/ 2>/dev/null
for run in 1 2 3; do for side in base head; do
  P=$D/sc-$side; port=$((18100 + run))
  bin=~/.cache/minipc-rust-build/targets/$(printf %s "$P/probe" | sha256sum | cut -c1-20)/release/probe
  strace -f -c -o "$D/sc-$side-$run.txt" "$bin" $port plain > "$D/sc-$side-$run.log" 2>&1 &
  pid=$!
  for i in $(seq 50); do grep -q READY "$D/sc-$side-$run.log" && break; sleep 0.2; done
  python3 "$D/pipe16n.py" $port 64 500 > "$D/sc-$side-$run.client" 2>&1
  kill -TERM $(pgrep -P $pid) 2>/dev/null; for i in $(seq 50); do kill -0 $pid 2>/dev/null || break; sleep 0.2; done; kill -KILL $(pgrep -P $pid) 2>/dev/null; wait $pid
  echo "$(date -u +%H:%M:%S) SC $side $run $(tail -n 2 "$D/sc-$side-$run.txt" | head -1)" >> "$D/read2.progress"
done; done
echo SC64DONE >> "$D/read2.progress"