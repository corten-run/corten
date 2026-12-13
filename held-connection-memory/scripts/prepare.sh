#!/usr/bin/env bash
# prepare.sh: in the kit's image, a clone of the branch at the head, the probes of base, prev and
# head (bench/request-cost/build.sh), and -Zprint-type-sizes of the probe at each (sizes.sh).
# Env: BUNDLE (a git bundle of the head), WORK, OUT, BASE, PREV, HEAD.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
git config --global --add safe.directory '*'
mkdir -p "$WORK" "$OUT/logs" "$OUT/sizes"
[ -d "$WORK/src" ] || git clone -q "$BUNDLE" "$WORK/src"
cd "$WORK/src" && git fetch -q "$BUNDLE" '+refs/heads/*:refs/heads/*' && git checkout -q --detach "$HEAD"
for c in $BASE $PREV $HEAD; do
  sh bench/request-cost/build.sh $c "$WORK/probes" > "$OUT/logs/probe-build-${c:0:10}.log" 2>&1 && echo "probe ${c:0:10} built" || echo "PROBE FAILED $c"
done
declare -A sha=([base]=$BASE [prev]=$PREV [head]=$HEAD)
for b in base prev head; do
  rm -rf "$WORK/trees/$b"; mkdir -p "$WORK/trees/$b"
  git archive "${sha[$b]}" Cargo.toml Cargo.lock README.md crates docs bench/request-cost/probe | tar -x -m -C "$WORK/trees/$b"
  echo "sizes $b $(bash "$here/sizes.sh" "$WORK/trees/$b" "$OUT/sizes/$b.txt")"
done
echo PREPAREDONE
