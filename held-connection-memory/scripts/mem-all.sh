#!/usr/bin/env bash
# mem-all.sh <base server> <head server>: two rounds of base and head over TLS and plain HTTP,
# the builds' order alternating. Env as mem.sh.
set -uo pipefail
ulimit -n 524288 || true
here=$(cd "$(dirname "$0")" && pwd)
for round in 1 2; do
  order="base head"; [[ $round == 2 ]] && order="head base"
  for mode in tls plain; do
    for b in $order; do
      server=$1; [[ $b == head ]] && server=$2
      bash "$here/mem.sh" "$b-$mode-$round" "$server" "$mode" || echo "FAILED $b-$mode-$round"
    done
  done
done
echo MEMDONE
