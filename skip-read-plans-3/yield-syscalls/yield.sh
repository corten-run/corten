#!/bin/bash
# yield.sh <dir>: the example probe's system calls under strace -f -c on the base, the old head and
# the head, each built (release, the probe's own Cargo.lock) into <dir>/y-<side>/probe, for 64 kept
# connections each writing 16 pipelined requests at a time, 500 writes each (512,000 requests), four
# runs a side, interleaved. Each run starts the probe, sends its requests with pipe16n.py, then stops
# the probe with SIGTERM to strace's child.
set -u
D=$1; mkdir -p "$D/runs"
for run in 1 2 3 4; do for side in base old head; do
  bin=$D/y-$side/release/probe; port=$((18200 + run)); o=$D/runs/$side-$run
  strace -f -c -o "$o.txt" "$bin" $port plain > "$o.log" 2>&1 &
  pid=$!
  for i in $(seq 50); do grep -q READY "$o.log" && break; sleep 0.2; done
  python3 "$D/pipe16n.py" $port 64 500 > "$o.client" 2>&1
  kill -TERM $(pgrep -P $pid) 2>/dev/null
  for i in $(seq 50); do kill -0 $pid 2>/dev/null || break; sleep 0.2; done
  kill -KILL $(pgrep -P $pid) 2>/dev/null; wait $pid
done; done
