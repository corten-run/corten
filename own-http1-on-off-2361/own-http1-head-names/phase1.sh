#!/bin/sh
set -eu
root=/root/cycles-2233
repo=$root/repo
kit=$repo/bench/placement
plan=$root/plan.json
base=371e7aea5c0c88ba67ad1073750ad462671ade76
head=24af1bcbf59a620351b5ced69b33c4f719f5612f
ref=refs/remotes/origin/perf/own-http1-head-names
umask 077
trap 'status=$?; printf "%s\n" "$status" >"$root/phase1.status.tmp"; mv "$root/phase1.status.tmp" "$root/phase1.status"' EXIT
unset DRYRUN DRY_K DRY_R DRY_TURN
printf 'Phase 1 started %s\n' "$(date -u +%FT%TZ)"
setup=$root/bootstrap/bench/placement/setup.sh
if [ "${1:-}" != --staged ]; then
    mkdir "$root/bootstrap"
    tar -xf "$root/kit-setup.tar" -C "$root/bootstrap"
    sh "$setup" 1.100.0 >"$root/setup.out" 2>&1
    printf 'Setup: %s\n' "$(tail -n 1 "$root/setup.out")"
    git -c init.defaultBranch=scratch init --quiet "$repo"
    git -C "$repo" bundle verify "$root/inputs.bundle"
    git -C "$repo" fetch --no-tags "$root/inputs.bundle" "$ref:refs/heads/benchmark-input"
    git -C "$repo" -c core.hooksPath=/dev/null checkout --quiet --detach "$head"
    cp -R "$repo/bench/request-cost/probe" "$root/probe"
fi
test "$(git -C "$repo" rev-parse HEAD)" = "$head"
test "$(git -C "$repo" rev-parse refs/heads/benchmark-input)" = "$head"
test "$(git -C "$repo" rev-parse "$base^{commit}")" = "$base"
git -C "$repo" merge-base --is-ancestor "$base" "$head"
cmp "$setup" "$kit/setup.sh"
diff -qr "$repo/bench/request-cost/probe" "$root/probe"
node "$kit/plan.mjs" "$plan" >"$root/declaration.out" 2>&1
printf '%s\n' PLAN-VALIDATED
sed -n '1p; /: inputs: sha256/p' "$root/declaration.out"
# Verify the generated requests use the exact seven browser lines, with only
# the separate Host line supplied by the placement kit rather than the probe.
node --input-type=module - "$plan" "$repo" <<'JS'
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
const [p, r] = process.argv.slice(2);
const {cases} = await import(pathToFileURL(`${r}/bench/request-cost/requests.mjs`));
const {wireBytes} = await import(pathToFileURL(`${r}/bench/placement/request.mjs`));
const names = {getbrowser: 'get-browser-own', pagebrowser: 'page-browser-own', get: 'get-own'};
for (const w of JSON.parse(readFileSync(p)).workloads) {
  const port = 18081;
  const expected = cases[names[w.name]].request(port).toString('latin1');
  const generated = wireBytes(w.request, port).toString('latin1');
  assert.equal(generated, expected.replace(`\r\nHost: localhost:${port}\r\n`, `\r\nHost: 127.0.0.1:${port}\r\n`));
  console.log(`${w.name}: generated request matches the request-cost case apart from loopback Host spelling`);
}
JS
for w in pagebrowser getbrowser get; do
    work=$root/dry-$w
    mkdir "$work"
    printf 'Dry gated workload: %s\n' "$w"
    DRYRUN=1 node "$kit/plan.mjs" "$plan" gated "$w" "$work" >"$work/plan.out" 2>&1
    node -e 'const p = require(process.argv[1]); if (p.part !== "gated" || p.dry?.K !== 6 || p.dry?.R !== 2 || p.dry?.seconds !== 1) process.exit(1)' "$work/plan/resolved.json"
    sh "$kit/build.sh" "$work" >"$work/build.out" 2>&1
    grep -E '^((base|head) built in |BUILD-DONE)' "$work/build.out"
    sh "$kit/run.sh" "$work" >"$work/run.out" 2>&1
    grep -E 'placements answer as their unpadded binary|^RUN-ENDED|^ALL-DONE' "$work/run.out"
    grep -q '^RUN-ENDED complete:' "$work/run.out"
    test -f "$work/results/DRYRUN"
    for comparison in "aa-$w" "change-$w"; do
        set -- "$work/results/$comparison"/p*/answers/verdict.txt
        test "$#" -eq 6
        for verdict do
            grep -Hx 'answers: same' "$verdict"
            test ! -s "${verdict%/*}/diff.txt"
        done
    done
    for log in "$work/results/change-$w"/p*/serve-A.log "$work/results/change-$w"/p*/serve-B.log; do
        grep -m 1 -H '^READY .* own_http1=on$' "$log"
    done
    answers=$work/results/change-$w/p001/answers
    for side in A B; do
        case $w in
            pagebrowser)
                encoding=$(grep -i -m 1 -H '^content-encoding: zstd' "$answers/$side.raw-headers")
                printf '%s\n' "$encoding" | tr -d '\r' ;;
            *) printf 3 | cmp - "$answers/$side.body" ;;
        esac
    done
done
if ss -ltnH | grep -E ':(18081|18082|18083)( |$)'; then
    printf '%s\n' 'Unexpected listener on a placement kit port' >&2
    exit 1
fi
printf 'Phase 1 ended %s\n' "$(date -u +%FT%TZ)"
