#!/bin/sh
# Start once, only after the declaration is posted. --check never builds or runs a part.
set -u
umask 077
ROOT=/root/cycles-bodies
REPO=$ROOT/repo
KIT=$REPO/bench/placement
PLAN=$ROOT/plan.json
PLANSHA=032ddf6b794440ebba6208aa165a8acfad1d7059f4a3b39d1c9bb524aaa2be4e
POSTSHA=d5d5cfa5eca08821123fffb0820914cc7cab9181fea63728021b19bbe9eed063
GETSHA=21d423c387fbdb7464c74847cf97beed98db36d44024f63d43bc6e1b9d591172
PIPESHA=997e709b468f8913d79a9781f78768e5df7e6d640e170fbcb4e7794d213617bb
BASE=ace12e5c2efabbdc8033f9062724eb062ce9f025
HEAD=659be93f1d2110c2a646877c865fab4029051025
RUN=$ROOT/run
L=$ROOT/log
S=$L/status
now() { date -u +%FT%TZ; }
sum() { sha256sum <"$1" | cut -d' ' -f1; }
refuse() { printf 'run-all: %s\n' "$*" >&2; exit 2; }
unset DRYRUN DRY_K DRY_R DRY_TURN PROBE_OWN_HTTP1
[ ! -f "$HOME/.cargo/env" ] || . "$HOME/.cargo/env"

precheck() {
    [ -f "$ROOT/phase1.status" ] && [ "$(cat "$ROOT/phase1.status")" = 0 ] || refuse 'successful Phase 1 required'
    [ ! -e "$L" ] && [ ! -e "$RUN" ] || refuse 'already started here'
    listeners=$(ss -ltnH) || refuse 'could not check listeners'
    if printf '%s\n' "$listeners" | grep -qE ':(18081|18082|18083|9099)([[:space:]]|$)'; then
        refuse 'placement or completion port already in use'
    fi
    [ "$(sum "$PLAN")" = "$PLANSHA" ] || refuse 'plan differs from declaration'
    [ "$(git -C "$REPO" rev-parse HEAD)" = "$BASE" ] || refuse 'kit checkout is not pinned to the base'
    [ "$(git -C "$REPO" rev-parse refs/heads/benchmark-input)" = "$HEAD" ] || refuse 'input ref is not the declared head'
    changes=$(git -C "$REPO" status --porcelain --untracked-files=all -- bench/placement bench/request-cost/requests.mjs) || refuse 'could not verify the kit checkout'
    [ -z "$changes" ] || refuse 'kit checkout is not clean'
    declared=$(node "$KIT/plan.mjs" "$PLAN") || refuse 'plan validation failed'
    for line in "post $POSTSHA" "get $GETSHA" "pipeline $PIPESHA"; do
        name=${line%% *}; hash=${line#* }
        printf '%s\n' "$declared" | grep -Fq "$name: inputs: sha256 $hash over " || refuse "$name inputs differ from declaration"
    done
}

quiet() {
    i=0
    while [ "$i" -lt 90 ] && pgrep -f '^sshd-session: root@' >/dev/null; do sleep 10; i=$((i + 1)); done
    left=$(pgrep -f '^sshd-session: root@' | wc -l)
    echo "$1: waited $((i * 10)) s for SSH sessions to end; $left left" >>"$S"
    [ "$left" -eq 0 ]
}

# Don't start a part forecast to go past about 16 h. Reserve the later fixed
# pilots, not an assumed gated K; never lower K or stop turns to fit the budget.
budget() { # <placement count> <fixed overhead> <later pilots>
    elapsed=$(( $(date +%s) - STARTED ))
    need=$(( 85 * $1 + $2 + $3 * (85 * 100 + 600) ))
    if [ "$((elapsed + need))" -gt 57600 ]; then
        echo "$W $N: not started; estimated ${need}s with later pilot reserve, ${elapsed}s elapsed, 16h budget" >>"$S"
        return 1
    fi
}

part() {
    W=$1; N=$2; WANT=$3; later=$4; shift 4
    WORK=$RUN/$W-$N
    taskset -c 7 node "$KIT/plan.mjs" "$PLAN" "$N" "$W" "$WORK" "$@" >"$L/$W-$N.plan.out" 2>&1 </dev/null
    rc=$?
    echo "$W $N: plan exit $rc $(now): $(tail -n 1 "$L/$W-$N.plan.out" | cut -c1-200)" >>"$S"
    [ "$rc" -eq 0 ] || return 1
    got=$(sum "$WORK/plan/inputs.sha256")
    [ "$got" = "$WANT" ] || { echo "$W $N: REFUSED, inputs list $got, DECLARED $WANT" >>"$S"; return 1; }
    [ "$(sum "$WORK/plan/plan.json")" = "$PLANSHA" ] || { echo "$W $N: REFUSED, resolved plan differs from declaration" >>"$S"; return 1; }
    placements=$(node -e 'const r = require(process.argv[1]); if (r.dry || r.part !== process.argv[2] || !Array.isArray(r.schedule) || !r.schedule.length) process.exit(1); console.log(r.schedule.length)' "$WORK/plan/resolved.json" "$N") || {
        echo "$W $N: REFUSED, not a resolved non-dry schedule" >>"$S"; return 1;
    }
    budget "$placements" 600 "$later" || return 1
    sh "$KIT/build.sh" "$WORK" >"$L/$W-$N.build.out" 2>&1 </dev/null
    rc=$?
    echo "$W $N: build exit $rc $(now): $(tail -n 1 "$L/$W-$N.build.out" | cut -c1-200)" >>"$S"
    [ "$rc" -eq 0 ] || return 1
    quiet "$W $N" || { echo "$W $N: REFUSED, SSH session still present" >>"$S"; return 1; }
    budget "$placements" 300 "$later" || return 1
    echo "$W $N: run start $(now)" >>"$S"
    sh "$KIT/run.sh" "$WORK" >"$WORK/run.out" 2>&1 </dev/null
    rc=$?
    echo "$W $N: run exit $rc $(now): $(grep '^RUN-ENDED ' "$WORK/run.out" | tail -n 1 | cut -c1-200)" >>"$S"
    return "$rc"
}

workload() {
    W0=$1; WANT0=$2; later0=$3
    part "$W0" pilot "$WANT0" "$later0" || { echo "$W0: stopped at its pilot" >>"$S"; return; }
    taskset -c 7 node "$KIT/pilot.mjs" "$RUN/$W0-pilot/results" >"$L/$W0-pilot.pilot.out" 2>&1 </dev/null
    rc=$?
    echo "$W0 pilot: pilot.mjs exit $rc $(now)" >>"$S"
    [ "$rc" -eq 0 ] || { echo "$W0: pilot did not size a gated part" >>"$S"; return; }
    part "$W0" gated "$WANT0" "$later0" --sized-from "$RUN/$W0-pilot/results" || { echo "$W0: gated part did not complete; keep all evidence" >>"$S"; return; }
    taskset -c 7 node "$KIT/report.mjs" "$RUN/$W0-gated/results" >"$L/$W0-gated.report.md" 2>"$L/$W0-gated.report.err" </dev/null
    echo "$W0 gated: report.mjs exit $? $(now)" >>"$S"
}

case $#:${1:-} in 0:|1:--check) ;; *) refuse 'usage: run-all.sh [--check]' ;; esac
precheck
if [ "${1:-}" = --check ]; then
    echo 'run-all: precheck passed; no build, run, or listener started'
    exit 0
fi
# mkdir is the one-start reservation even if two launches pass the precheck.
mkdir "$L" || refuse 'could not reserve log directory'
mkdir "$RUN" || refuse 'could not create run directory'
STARTED=$(date +%s)
echo "asked $(now)" >"$S"
workload post "$POSTSHA" 2
workload get "$GETSHA" 1
workload pipeline "$PIPESHA" 0
echo "ALL-ENDED $(now)" >>"$S"
exec taskset -c 7 node -e "require('net').createServer(s=>{s.on('error',()=>{});s.end()}).listen(9099)"
