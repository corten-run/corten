#!/bin/sh
# Run each workload once, in order. The pilot alone sizes its gated part.
set -u
ROOT=/root/cycles-onoff2
KIT=$ROOT/repo/bench/placement
PLAN=$ROOT/plan.json
PLANSHA=def7d307a115b9f2d910556ebab3feddfcc4c37a51df415405e96026992523e5
RUN=$ROOT/run
L=$ROOT/log
S=$L/status
now() { date -u +%FT%TZ; }
unset DRYRUN DRY_K DRY_R DRY_TURN PROBE_OWN_HTTP1
[ -f "$ROOT/phase1.status" ] && [ "$(cat "$ROOT/phase1.status")" = 0 ] || { echo 'run-all: successful Phase 1 required' >&2; exit 2; }
[ ! -e "$L" ] && [ ! -e "$RUN" ] || { echo 'run-all: already started here' >&2; exit 2; }
listeners=$(ss -ltnH) || exit 2
if printf '%s\n' "$listeners" | grep -qE ':(18081|18082|18083|9099)([[:space:]]|$)'; then
    echo 'run-all: placement or completion port already in use' >&2
    exit 2
fi
mkdir "$L" "$RUN" || exit 2
echo "asked $(now)" >"$S"
[ ! -f "$HOME/.cargo/env" ] || . "$HOME/.cargo/env"

quiet() {
    # The launching SSH session must close before any turns. Give sshd up to 15 minutes.
    i=0
    while [ "$i" -lt 90 ] && pgrep -f '^sshd-session: root@' >/dev/null; do sleep 10; i=$((i + 1)); done
    left=$(pgrep -f '^sshd-session: root@' | wc -l)
    echo "$1: waited $((i * 10)) s for SSH sessions to end; $left left" >>"$S"
    [ "$left" -eq 0 ]
}

part() {
    W=$1; N=$2; WANT=$3; shift 3
    WORK=$RUN/$W-$N
    node "$KIT/plan.mjs" "$PLAN" "$N" "$W" "$WORK" "$@" >"$L/$W-$N.plan.out" 2>&1 </dev/null
    rc=$?
    echo "$W $N: plan exit $rc $(now): $(tail -n 1 "$L/$W-$N.plan.out" | cut -c1-200)" >>"$S"
    [ "$rc" -eq 0 ] || return 1
    got=$(sha256sum <"$WORK/plan/inputs.sha256" | cut -d' ' -f1)
    [ "$got" = "$WANT" ] || { echo "$W $N: REFUSED, inputs list $got, DECLARED $WANT" >>"$S"; return 1; }
    [ "$(sha256sum <"$WORK/plan/plan.json" | cut -d' ' -f1)" = "$PLANSHA" ] || { echo "$W $N: REFUSED, resolved plan differs from declaration" >>"$S"; return 1; }
    sh "$KIT/build.sh" "$WORK" >"$L/$W-$N.build.out" 2>&1 </dev/null
    rc=$?
    echo "$W $N: build exit $rc $(now): $(tail -n 1 "$L/$W-$N.build.out" | cut -c1-200)" >>"$S"
    [ "$rc" -eq 0 ] || return 1
    quiet "$W $N" || { echo "$W $N: REFUSED, SSH session still present" >>"$S"; return 1; }
    echo "$W $N: run start $(now)" >>"$S"
    sh "$KIT/run.sh" "$WORK" >"$WORK/run.out" 2>&1 </dev/null
    rc=$?
    echo "$W $N: run exit $rc $(now): $(grep '^RUN-ENDED ' "$WORK/run.out" | tail -n 1 | cut -c1-200)" >>"$S"
    return "$rc"
}

workload() {
    W0=$1; WANT0=$2
    part "$W0" pilot "$WANT0" || { echo "$W0: stopped at its pilot" >>"$S"; return; }
    node "$KIT/pilot.mjs" "$RUN/$W0-pilot/results" >"$L/$W0-pilot.pilot.out" 2>&1 </dev/null
    rc=$?
    echo "$W0 pilot: pilot.mjs exit $rc $(now)" >>"$S"
    [ "$rc" -eq 0 ] || { echo "$W0: pilot did not size a gated part" >>"$S"; return; }
    part "$W0" gated "$WANT0" --sized-from "$RUN/$W0-pilot/results" || { echo "$W0: stopped at its gated part" >>"$S"; return; }
    node "$KIT/report.mjs" "$RUN/$W0-gated/results" >"$L/$W0-gated.report.md" 2>"$L/$W0-gated.report.err" </dev/null
    echo "$W0 gated: report.mjs exit $? $(now)" >>"$S"
}

p=$(sha256sum <"$PLAN" | cut -d' ' -f1)
if [ "$p" != "$PLANSHA" ]; then
    echo "REFUSED: plan $p, DECLARED $PLANSHA" >>"$S"
else
    workload getbrowser c181d3afa506dad2aab6cd721d9f36eae540ab335913ee2266e1cb54e7382b0d
fi
echo "ALL-ENDED $(now)" >>"$S"
exec taskset -c 7 node -e "require('net').createServer(s=>{s.on('error',()=>{});s.end()}).listen(9099)"
