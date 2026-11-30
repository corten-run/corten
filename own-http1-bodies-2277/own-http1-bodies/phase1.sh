#!/bin/sh
set -eu
root=/root/cycles-bodies
repo=$root/repo
kit=$repo/bench/placement
plan=$root/plan.json
base=ace12e5c2efabbdc8033f9062724eb062ce9f025
head=659be93f1d2110c2a646877c865fab4029051025
umask 077
unset DRYRUN DRY_K DRY_R DRY_TURN PROBE_OWN_HTTP1
ports_free() {
    listeners=$(ss -ltnH)
    if printf '%s\n' "$listeners" | grep -E ':(18081|18082|18083|9099)([[:space:]]|$)'; then
        printf '%s\n' 'Unexpected listener on a placement or completion port' >&2
        exit 1
    fi
}
preflight() {
    ports_free
    grep -x SETUP-DONE "$root/setup.out"
    test "$(uname -m)" = x86_64
    test "$(getconf _NPROCESSORS_ONLN)" -eq 8
    lscpu >"$root/cpu.out"
    grep -E '^(Architecture|CPU\(s\)|Model name|Thread\(s\) per core):' "$root/cpu.out"
    test "$(git -C "$repo" rev-parse HEAD)" = "$base"
    test "$(git -C "$repo" rev-parse refs/heads/benchmark-input)" = "$head"
    git -C "$repo" merge-base --is-ancestor "$base" "$head"
    git -C "$repo" diff --exit-code "$base" "$head" -- bench/placement bench/request-cost/probe bench/request-cost/requests.mjs
    cmp "$root/bootstrap/bench/placement/setup.sh" "$kit/setup.sh"
    diff -qr "$repo/bench/request-cost/probe" "$root/probe"
    node "$kit/plan.mjs" "$plan" >"$root/declaration.out" 2>&1
    printf '%s\n' PLAN-VALIDATED
    sed -n '1p; /: inputs: sha256/p' "$root/declaration.out"
    node "$root/check-requests.mjs" "$plan" "$repo"
}
build() {
    preflight
    for w in post get pipeline; do
        work=$root/dry-$w
        mkdir "$work"
        printf 'Dry build: %s\n' "$w"
        DRYRUN=1 node "$kit/plan.mjs" "$plan" gated "$w" "$work" >"$work/plan.out" 2>&1
        node -e 'const p = require(process.argv[1]); if (p.part !== "gated" || p.dry?.K !== 6 || p.dry?.R !== 2 || p.dry?.seconds !== 1) process.exit(1)' "$work/plan/resolved.json"
        sh "$kit/build.sh" "$work" >"$work/build.out" 2>&1
        grep -E '^((base|head) built in |BUILD-DONE)' "$work/build.out"
    done
}
dry() {
    preflight
    node "$root/check-mode.mjs" "$plan" "$repo" "$root/dry-post/bin" "$root/mode"
    for w in post get pipeline; do
        work=$root/dry-$w
        printf 'Dry gated workload: %s\n' "$w"
        ports_free
        sh "$kit/run.sh" "$work" >"$work/run.out" 2>&1
        grep -x 'verify: 18 placements answer as their unpadded binary' "$work/run.out"
        grep -E '^RUN-ENDED complete:|^ALL-DONE$' "$work/run.out"
        grep -q '^RUN-ENDED complete:' "$work/run.out"
        grep -qx ALL-DONE "$work/run.out"
        grep -qx 'DRY RUN: K=6, R=2, 1 s turns; a test of the scripts, read for nothing' "$work/results/DRYRUN"
        case $w in post) body=23; count=1 ;; get) body=3; count=1 ;; pipeline) body=ok; count=16 ;; esac
        for comparison in "aa-$w" "change-$w"; do
            set -- "$work/results/$comparison"/p*/answers/verdict.txt
            test "$#" -eq 6
            for verdict do
                grep -qx 'answers: same' "$verdict"
                answers=${verdict%/*}
                test -f "$answers/diff.txt" && test ! -s "$answers/diff.txt" || exit 1
                for side in A A-again B; do
                    for n in $(seq "$count"); do
                        case $count in 1) suffix= ;; *) suffix=.$n ;; esac
                        printf %s "$body" | cmp - "$answers/$side$suffix.body"
                    done
                done
                grep -qx 'READY api on 18081 own_http1=on' "$answers/../serve-A.log"
                grep -qx 'READY api on 18082 own_http1=on' "$answers/../serve-B.log"
            done
            printf '%s: all 6 placements have answers: same and empty diffs, both READY own_http1=on, %s ordered reply/replies of %s\n' "$comparison" "$count" "$body"
        done
        ports_free
    done
}
case ${1:-} in
    build) step=build ;;
    dry) step=phase1 ;;
    *) exit 2 ;;
esac
trap 'rc=$?; printf "%s\n" "$rc" >"$root/$step.status.tmp"; mv "$root/$step.status.tmp" "$root/$step.status"' EXIT
printf '%s started %s\n' "$1" "$(date -u +%FT%TZ)"
"$1"
printf '%s ended %s\n' "$1" "$(date -u +%FT%TZ)"
