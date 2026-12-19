#!/usr/bin/env bash
# timer-perwait: the hosted Request Cost plan locally, in the kit's image. In a worktree at a merge
# whose first parent is main (the base) and second the head: job.sh build, job.sh read, then
# compare.mjs.
set -uo pipefail
wt=$WT
B=$S/rc-builds
out=$S/rc-out
mkdir -p "$out"
cd "$wt"
export STOP_AT=$(( $(date +%s) + 30000 ))
bash bench/request-cost/job.sh build "$B" > "$out/build.log" 2>&1; echo "build $?" >> "$out/status"
bash bench/request-cost/job.sh read "$B" "$CPU" > "$out/read.log" 2>&1; echo "read $?" >> "$out/status"
printf 'Request path: counted\n' > "$out/description.md"
node bench/request-cost/compare.mjs "$B/base" "$B/head" --description "$out/description.md" --base "$(cat "$B/base/commit")" --head "$(cat "$B/head/commit")" > "$out/table.md" 2> "$out/compare.err"; echo "compare $?" >> "$out/status"
echo FULLDONE >> "$out/status"