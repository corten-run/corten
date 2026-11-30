#!/bin/sh
# run-all.sh: the declared plan's three workloads, in the plan's order, each once: its pilot part,
# the kit's reading of the pilot (pilot.mjs), its gated part resolved from that pilot
# (plan.mjs gated --sized-from, which refuses a pilot that is not eligible or sizes no K), the
# gated run, and the kit's report. A workload whose step fails is left as it is and the next one
# starts; nothing is run again. When all have ended a listener on port 9099, on the plan's driver
# CPU, says so.
set -u
ROOT=/root/cycles-2233
KIT=$ROOT/repo/bench/placement
PLAN=$ROOT/plan.json
PLANSHA=e475d20fb874094da543d0ed72e1a5785ac52d0d495a54a8b27a7a7bfc94a348
RUN=$ROOT/run
L=$ROOT/log
S=$L/status
now() { date -u +%FT%TZ; }
[ ! -e $L ] && [ ! -e $RUN ] || { echo "run-all: already started here" >&2; exit 2; }
if ss -ltnH | grep -q ':9099 '; then echo "run-all: something listens on 9099" >&2; exit 2; fi
mkdir -p $RUN $L
echo "asked $(now)" >$S
[ ! -f "$HOME/.cargo/env" ] || . "$HOME/.cargo/env"

quiet() {
    # sshd keeps a session whose client left for some minutes: wait, 15 minutes at most, so no
    # login is there in a turn.
    i=0
    while [ $i -lt 90 ] && pgrep -f '^sshd-session: root@' >/dev/null; do sleep 10; i=$((i + 1)); done
    echo "$1: waited $((i * 10)) s for ssh sessions to end; $(pgrep -f '^sshd-session: root@' | wc -l) left" >>$S
}

part() {
    # part <workload> <pilot|gated> <declared inputs-list SHA-256> [plan.mjs arguments]
    W=$1; N=$2; WANT=$3; shift 3
    WORK=$RUN/$W-$N
    node $KIT/plan.mjs $PLAN $N $W $WORK "$@" >$L/$W-$N.plan.out 2>&1 </dev/null
    rc=$?
    echo "$W $N: plan exit $rc $(now): $(tail -n 1 $L/$W-$N.plan.out | cut -c1-200)" >>$S
    [ $rc -eq 0 ] || return 1
    got=$(sha256sum <$WORK/plan/inputs.sha256 | cut -d' ' -f1)
    [ "$got" = "$WANT" ] || { echo "$W $N: REFUSED, inputs list $got, DECLARED $WANT" >>$S; return 1; }
    sh $KIT/build.sh $WORK >$L/$W-$N.build.out 2>&1 </dev/null
    rc=$?
    echo "$W $N: build exit $rc $(now): $(tail -n 1 $L/$W-$N.build.out | cut -c1-200)" >>$S
    [ $rc -eq 0 ] || return 1
    quiet "$W $N"
    echo "$W $N: run start $(now)" >>$S
    sh $KIT/run.sh $WORK >$WORK/run.out 2>&1 </dev/null
    rc=$?
    echo "$W $N: run exit $rc $(now): $(grep '^RUN-ENDED ' $WORK/run.out | tail -n 1 | cut -c1-200)" >>$S
    return $rc
}

workload() {
    W0=$1; WANT0=$2
    part $W0 pilot $WANT0 || { echo "$W0: stopped at its pilot" >>$S; return; }
    node $KIT/pilot.mjs $RUN/$W0-pilot/results >$L/$W0-pilot.pilot.out 2>&1 </dev/null
    echo "$W0 pilot: pilot.mjs exit $? $(now)" >>$S
    part $W0 gated $WANT0 --sized-from $RUN/$W0-pilot/results || { echo "$W0: stopped at its gated part" >>$S; return; }
    node $KIT/report.mjs $RUN/$W0-gated/results >$L/$W0-gated.report.md 2>$L/$W0-gated.report.err </dev/null
    echo "$W0 gated: report.mjs exit $? $(now)" >>$S
}

p=$(sha256sum <$PLAN | cut -d' ' -f1)
if [ "$p" != "$PLANSHA" ]; then
    echo "REFUSED: plan $p, DECLARED $PLANSHA" >>$S
else
    workload getbrowser c181d3afa506dad2aab6cd721d9f36eae540ab335913ee2266e1cb54e7382b0d
    workload pagebrowser 4640f351b08c7a7672670b4a3663ff98d274851070219f2d1547f5230e354ffc
    workload get 21d423c387fbdb7464c74847cf97beed98db36d44024f63d43bc6e1b9d591172
fi
echo "ALL-ENDED $(now)" >>$S
exec taskset -c 7 node -e "require('net').createServer(s=>{s.on('error',()=>{});s.end()}).listen(9099)"
