#!/bin/bash
# kit-in.sh <merge checkout> <directory> <cpu> <step>: the hosted Request Cost job's steps, in one
# container. step build: both sides. step read: the kept and turnover parts in copies of the
# build, sealed and assembled, then the table and the requested-bytes report. Progress in <dir>/progress.
set -u
m=$1; d=$2; cpu=$3; step=$4
cd "$m" || exit 1
mkdir -p "$d"
say() { echo "$(date -u +%H:%M:%S) $*" >> "$d/progress"; }
export GITHUB_SHA=$(git rev-parse HEAD) GITHUB_RUN_ID=1 GITHUB_RUN_ATTEMPT=1
if [ "$step" = build ]; then
  mkdir -p "$d/rc"
  bash bench/request-cost/job.sh build "$d/rc" > "$d/build.out" 2>&1; say "BUILD $?"
  exit 0
fi
for part in kept turnover; do
  rm -rf "$d/rc-$part"; cp -a "$d/rc" "$d/rc-$part"
  STOP_AT=$(( $(date +%s) + 14400 )) bash bench/request-cost/job.sh read "$d/rc-$part" "$cpu" --reuse-identical --part "$part" > "$d/read-$part.out" 2>&1; say "READ $part $?"
  rm -rf "$d/ev-$part"
  node bench/request-cost/shards.mjs seal "$d/rc-$part" "$part" "$d/ev-$part" "$cpu" > "$d/seal-$part.out" 2>&1; say "SEAL $part $?"
done
rm -rf "$d/joined"
node bench/request-cost/shards.mjs assemble "$d/rc" "$d/ev-kept" "$d/ev-turnover" "$d/joined" > "$d/assemble.out" 2>&1; say "ASSEMBLE $?"
node bench/request-cost/compare.mjs "$d/joined/base" "$d/joined/head" --description "$d/description.md" \
  --base "$(cat "$d/joined/base/commit")" --head "$(cat "$d/joined/head/commit")" --collection "$d/joined/collection" \
  --source-commits > "$d/table.md" 2> "$d/compare.err"; say "COMPARE $?"
node bench/request-cost/bytes.mjs "$d/rc/bin/$(cat "$d/rc/base/commit")" "$d/rc/bin/$(cat "$d/rc/head/commit")" "$cpu" > "$d/bytes.md" 2> "$d/bytes.err"; say "BYTES $?"
say KITDONE
