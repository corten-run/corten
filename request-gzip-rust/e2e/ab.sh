#!/bin/bash
# interleaved rounds: base ld rust (rotated). Results in runs/ab-<arm>-<round>.txt
cd "$(dirname "$0")"
arms=(base ld rust)
for r in $(seq 1 ${ROUNDS:-5}); do
  for k in 0 1 2; do
    a=${arms[$(( (k + r) % 3 ))]}
    BIN=$PWD/bin-$a ./srv.sh start f 12,13,28,29 >/dev/null
    LCPU=4-11,20-27 LT=8 ./load.sh ab-$a-$r 512 10s >/dev/null
    echo "$r $a $(grep -E 'requests in' runs/ab-$a-$r.txt | awk '{print $1}') $(grep Bandwidth runs/ab-$a-$r.txt | awk '{print $2}') $(tail -1 runs/ab-$a-$r.txt)"
  done
done
./srv.sh stop
