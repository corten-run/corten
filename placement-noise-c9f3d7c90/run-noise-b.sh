#!/bin/sh
# Completes the noise experiment: the first launch ran normal-a and fast-a, then its budget
# guard (fast blocks underestimated: 1205 s measured against 970 s) stopped it before fast-b.
# This runs only fast-b then normal-b, same plans, pads, binaries, probe and checks, and
# appends to the same run status, so the four blocks keep their normal-fast-fast-normal order.
set -eu
umask 077
ROOT=/root/cycles-switches
BUNDLE=$ROOT/noise
REPO=$ROOT/repo
KIT=$REPO/bench/placement
RUN=$BUNDLE/run
BASE=c9f3d7c90e9d97751eb13f56a6bc09785ce618c2
GET_INPUTS=17917e16b0a4fbb748926693965b9e8afa397bb0114a206a117f3c00c791a8ba
LIMIT=4200
status=$RUN/status
outcome='unexpected exit'
now() { date -u +%FT%TZ; }
say() { printf '%s\n' "$*" >>"$status"; printf '%s\n' "$*"; }
finish() {
    rc=$?
    trap - 0 HUP INT TERM
    say "NOISE-ENDED $rc $(now) $outcome"
    say ALL-ENDED
    exit "$rc"
}
# Until the reservation below, a refusal only prints: the run's status is left untouched.
fail() { outcome=$*; printf 'failed: %s\n' "$*"; exit 1; }
refuse() { outcome="refused: $*"; printf 'refused: %s\n' "$*"; exit 2; }
stopped_after_fast_a() {
    [ "$(grep '^BLOCK-END ' "$status" | cut -d' ' -f2 | tr '\n' ' ')" = 'normal-a fast-a ' ] &&
        [ "$(grep -Ec '^BLOCK-END (normal-a|fast-a) [0-9]+ [^ ]+$' "$status")" = 2 ] &&
        tail -n 2 "$status" | head -n 1 | grep -q '^NOISE-ENDED 1 [^ ]* budget: fast-b not started at this stage; no blocks retried$' &&
        [ "$(tail -n 1 "$status")" = ALL-ENDED ]
}
[ "$#" -eq 0 ] || refuse 'usage: sh run-noise-b.sh'
[ -f "$status" ] && [ -d "$RUN/normal-a" ] && [ -d "$RUN/fast-a" ] || refuse 'the first two blocks are not there'
[ ! -e "$RUN/fast-b" ] && [ ! -e "$RUN/normal-b" ] && [ ! -e "$RUN/live" ] && [ ! -e "$RUN/b-reserved" ] || refuse 'a later block or continuation already exists'
stopped_after_fast_a || refuse 'status is not the budget stop after normal-a and fast-a'
unset DRYRUN DRY_K DRY_R DRY_TURN NODE_OPTIONS NODE_PATH PROBE_OWN_HTTP1

check_idle() {
    [ -f "$ROOT/log/status" ] && grep -Eq '^ALL-ENDED([[:space:]]|$)' "$ROOT/log/status" || refuse 'the prior run lacks ALL-ENDED'
    [ "$(tail -n 1 "$ROOT-2/log/status" 2>/dev/null | cut -d' ' -f1)" = ALL-ENDED ] || refuse 'the rerun has not recorded ALL-ENDED as its last line'
    listeners=$(ss -H -ltn) || refuse 'could not check listening TCP sockets'
    if printf '%s\n' "$listeners" | awk '$4 ~ /:(18081|18082|18083|9099)$/ { found=1 } END { exit !found }'; then
        refuse 'a kit or prior completion listener is still running (18081-18083 or 9099)'
    fi
    pattern='(^|[[:space:]/])(after-noise\.sh|run-all\.sh|phase1\.sh|run\.sh|build\.sh|verify\.sh|turns\.sh|selftest\.sh|serve\.mjs|count-pairs\.mjs)([[:space:]]|$)|[.]listen[(]9099[)]'
    rc=0; pgrep -f "$pattern" >/dev/null || rc=$?
    [ "$rc" = 1 ] || refuse 'a placement process is still running, or could not be checked'
    rc=0; pgrep -x 'wrk|perf|probe|base-p[0-9]+|head-p[0-9]+' >/dev/null || rc=$?
    [ "$rc" = 1 ] || refuse 'wrk, perf or a probe is still running, or could not be checked'
}

quiet() {
    check_idle
    i=0
    while :; do
        rc=0; pgrep -f '^sshd(-session)?: .*@' >/dev/null || rc=$?
        [ "$rc" != 1 ] || break
        [ "$rc" = 0 ] && [ "$i" -lt 30 ] || refuse 'SSH session still active or could not be checked'
        sleep 1
        i=$((i + 1))
    done
    check_idle
    if systemctl is-active --quiet apt-daily.service apt-daily-upgrade.service || pgrep -x 'apt|apt-get|dpkg' >/dev/null || pgrep -f '^(/usr/bin/python3 )?/usr/bin/unattended-upgrade([[:space:]]|$)' >/dev/null; then
        refuse 'package maintenance active'
    fi
}

check_idle
[ "$(id -u)" = 0 ] || refuse 'this pinned setup is run as root'
[ "$(uname -r)" = '6.12.117+deb13-amd64' ] && [ "$(getconf _NPROCESSORS_ONLN)" = 8 ] &&
    grep -Fq 'Xeon(R) Platinum 8168' /proc/cpuinfo || refuse 'not the switch run kernel and CPU shape'
for cpu in 2 4 5 7; do taskset -c "$cpu" true || refuse "CPU $cpu unavailable"; done
[ "$(git -C "$REPO" rev-parse HEAD)" = "$BASE" ] || refuse 'kit checkout is not the pinned commit'
changes=$(git -C "$REPO" status --porcelain --untracked-files=all -- bench/placement bench/request-cost/probe bench/request-cost/requests.mjs) || refuse 'could not check kit checkout'
[ -z "$changes" ] || refuse 'kit checkout is not clean'
[ -f "$RUN/binaries.sha256" ] && [ -f "$RUN/pads.json" ] || refuse 'the first blocks left no binaries or pads record'
for b in normal-a fast-a; do
    cmp -s "$RUN/binaries.sha256" "$RUN/$b/bin/sha256.txt" || refuse "binaries record differs from $b's"
    cmp -s "$RUN/normal-a/results/kit-sha256.txt" "$RUN/$b/results/kit-sha256.txt" || refuse "kit record differs in $b"
done
order='fast-b normal-b'
for label in $order; do
    case "$label" in
        fast-b) want=68c5db5c0b0dfedfa576df610edc8945f77426b82a5071bb25e6e81dab9161c8;;
        normal-b) want=c52329222c1f374aef65f363bb4a58d4480515f63d87c67a1417cb94f220e12a;;
    esac
    [ "$(sha256sum <"$RUN/input/$label.json" | cut -d' ' -f1)" = "$want" ] || refuse "$label plan digest differs"
    grep -Fq "get: inputs: sha256 $GET_INPUTS over " "$RUN/$label.declaration" || refuse "$label probe or request inputs differ from switch-on get"
done
quiet

# Reserve, then check again under the reservation before writing to the run's status.
mkdir "$RUN/b-reserved" || refuse 'another continuation reserved the run'
stopped_after_fast_a || refuse 'status changed before the reservation'
trap finish 0
trap 'outcome=interrupted; exit 129' HUP
trap 'outcome=interrupted; exit 130' INT
trap 'outcome=interrupted; exit 143' TERM
start=$(date +%s)
say "NOISE-CONTINUE $(now) fast-b normal-b; first launch stopped by its budget guard after fast-a"

budget() {
    elapsed=$(( $(date +%s) - start ))
    say "BUDGET $label elapsed=$elapsed estimated-remaining=$1 limit=$LIMIT"
    [ "$((elapsed + $1))" -le "$LIMIT" ] || fail "budget: $label not started at this stage; no blocks retried"
}
block_cost() {
    case "$1" in normal-*) printf '%s\n' $((30 * 80 + 190));; fast-*) printf '%s\n' $((30 * 34 + 190));; esac
}
remaining=0
for label in $order; do remaining=$((remaining + $(block_cost "$label"))); done
for label in $order; do
    quiet
    budget "$remaining"
    began=$(date +%s)
    work=$RUN/live
    say "BLOCK-START $label $(now)"
    taskset -c 7 node "$KIT/plan.mjs" "$RUN/input/$label.json" pilot get "$work" >"$RUN/$label.plan.out" 2>&1 || fail "$label resolution failed"
    [ "$(sha256sum <"$work/plan/inputs.sha256" | cut -d' ' -f1)" = "$GET_INPUTS" ] || fail "$label resolved input digest differs"
    taskset -c 7 node --input-type=module - "$work/plan/resolved.json" "$label" "$BASE" <<'NODE' || fail "$label resolved shape or pads differ"
import { readFileSync, writeFileSync, existsSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
const [, , file, label, commit] = process.argv;
const r = JSON.parse(readFileSync(file, 'utf8'));
const fast = label.startsWith('fast');
if (r.name !== `noise-${label}` || r.dry !== null || r.part !== 'pilot' || r.workload !== 'get' ||
    r.K !== 30 || r.schedule.length !== 30 || r.R !== (fast ? 4 : 8) || r.seconds !== (fast ? 1 : 3) ||
    r.base !== commit || r.head !== commit || r.sides.join() !== 'base' ||
    r.load.threads !== 2 || r.load.connections !== 64 || r.placementSeconds !== 120 ||
    r.seed !== (label.endsWith('-a') ? 2026113001 : 2026113005) ||
    JSON.stringify(r.host.cpus) !== '{"server":2,"load":[4,5],"driver":7}') process.exit(1);
const pads = JSON.stringify([r.P, r.Q]);
const common = resolve(dirname(file), '../../pads.json');
if (existsSync(common)) {
    if (readFileSync(common, 'utf8') !== pads) process.exit(1);
} else process.exit(1);
NODE
    sh "$KIT/build.sh" "$work" >"$RUN/$label.build.out" 2>&1 </dev/null || fail "$label build failed; see $RUN/$label.build.out"
    for b in normal-a fast-a; do
        cmp -s "$RUN/$b/bin/sha256.txt" "$work/bin/sha256.txt" || fail "$label binaries differ from $b's"
    done
    quiet
    budget "$((remaining - 85))"
    say "TURNS-START $label $(now)"
    rc=0; sh "$KIT/run.sh" "$work" >"$RUN/$label.run.out" 2>&1 </dev/null || rc=$?
    wall=$(( $(date +%s) - began ))
    mv "$work" "$RUN/$label"
    [ "$rc" -eq 0 ] && grep -q '^RUN-ENDED complete:' "$RUN/$label.run.out" || fail "$label kit run did not complete; see its run output and retained results"
    cmp -s "$RUN/normal-a/results/kit-sha256.txt" "$RUN/$label/results/kit-sha256.txt" || fail "$label ran a different kit from normal-a's"
    say "BLOCK-END $label $wall $(now)"
    remaining=$((remaining - $(block_cost "$label")))
done
outcome=complete
