#!/bin/bash
# Retakes the readings the kit refused (no figure), as job.sh takes a reading.
set -u
checkout=$1; builds=/out/builds; kit=$checkout/bench/request-cost
cd "$checkout"
export HOME=/out/home TMPDIR=/out/tmp REQUEST_COST_NATIVE=1
mkdir -p "$TMPDIR"
export GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=safe.directory GIT_CONFIG_VALUE_0='*'
for c in page page-public prefill-f32 prefill-f32-exact prefill-f64; do
  for side in base head; do
    out=$builds/$side/count-$c.json
    [ -s "$out" ] && continue
    commit=$(cat $builds/$side/commit)
    echo "$(date +%T) $side count-$c.json, retake"
    if REQUEST_COST_SOURCE_COMMIT=$commit timeout -k 10 120 node "$kit/count.mjs" "$builds/bin/$commit" --cpu 31 --json --cases "$c" > "$out" 2> "$out.said" < /dev/null; then
      cat "$out"; rm -f "$out.said"
    else
      cat "$out.said"; (grep -m1 '^Error: ' "$out.said" || tail -n1 "$out.said") >> "$out.refused"; rm -f "$out" "$out.said"
    fi
  done
done
printf 'Request path: counted\n' > /out/description.md
node "$kit/compare.mjs" "$builds/base" "$builds/head" --description /out/description.md --base "$(cat $builds/base/commit)" --head "$(cat $builds/head/commit)" --collection "$builds/collection" --source-commits > /out/table2.md 2> /out/compare2.err; echo "compare exit $?" > /out/status2
