#!/bin/sh
# run.sh --host-id: print the host record for a declaration without running a probe.
# run.sh <work dir>: turns the part in <work dir>/plan/ (plan.mjs) on the binaries build.sh made,
# with nothing else run or logged into on the host meanwhile. Start it detached, so a dropped
# session does not stop it:
#   nohup sh run.sh <work dir> ><work dir>/run.out 2>&1 &
# and collect <work dir>/results when run.out ends with ALL-DONE. Every way run.sh ends writes one
# line "RUN-ENDED <outcome>: <what>" and then ALL-DONE. Outcomes: complete, incomplete,
# report-refused, report-crashed (the schedule was run; report.mjs's exit 0, 1, 2 or anything
# else), and refused, perf-preflight-failed, verify-failed, killed, unexpected-exit (nothing or
# not all was turned).
#
# Comparisons (A is the CSV's base rows, B its head rows), placement i of workload <w>.
# There are K placements (4*K in balanced-phase mode) per comparison:
#   pilot-<w>    (part pilot) base-p<p_i> against base-p<q_i>: an A/A read only for the spread of
#                its placement medians
#   aa-<w>       (part gated) base-p<p_i> against base-p<q_i>: the change's base against itself
#   change-<w>   (part gated) base-p<p_i> against head-p<p_i>: the change, each side moved by the
#                same pad (q_i for head in balanced-phase mode)
# In order:
#   host         the plan's CPU model, when it names one, the CPU model of the A/A the K was
#                checked from, when it was, and the plan's CPUs; record the machine and boot;
#                then the plan's counters counted for a process attached to as a turn's server is,
#                each above zero and at 100%
#   record       what build.sh checked is copied into the results before any turn: the binaries'
#                SHA-256s, each placement's layout check, each side's unpadded map and its record
#                of sections aligned beyond 16 bytes, the second pads' lines when there are any,
#                each placement's link seed when the link order is shuffled, the probe's source
#                as built with the request script and the expected answer (checked again
#                against plan/inputs.sha256), and each build's environment;
#                host.txt names cargo's config files outside the probe, which nothing checks
#   verify       every placement answers as its side's unpadded binary (verify.sh); a failure
#                stops the run
#   placements   in the plan's seeded order (results/schedule.txt), each one run of turns.sh under
#                the plan's time limit: the two binaries' answers compared, one unrecorded pair,
#                then R recorded pairs, every turn on a freshly started binary on the server's
#                CPU, wrk on the load's CPUs, turns.sh and perf on the driver's. A placement that
#                fails (answers, a turn with a failed request, a counter under 100%, the time
#                limit) is reported and the run goes on; nothing is run again, so its comparison
#                has no bound
#   report       results/report.md and report.json (report.mjs)
# Every placement's placement.txt names the comparison, its two binaries with their SHA-256s, the
# run's id, the plan's SHA-256 and its place in the schedule, and gets its "ended" line only when
# all its pairs are in; report.mjs reads no placement that lacks any of them. A results directory
# that already holds anything is refused: a part is run once (CONTRIBUTING.md#pull-requests: "no
# placement is rerun, replaced or dropped for its result"). run.sh cannot see another work
# directory or host, so that a plan's part has not been run elsewhere is the author's to keep.
set -u
cpu_model() { awk -F': *' '/^model name/ { print $2; exit }' /proc/cpuinfo; }
record_host_id() {
    machine=$(cat /etc/machine-id) && boot=$(cat /proc/sys/kernel/random/boot_id) || return 1
    [ "${#machine}" -eq 32 ] && [ "$machine" != 00000000000000000000000000000000 ] && [ "${#boot}" -eq 36 ] || return 1
    printf '%s\n' "$machine" | LC_ALL=C grep -Eq '^[0-9a-f]{32}$' || return 1
    printf '%s\n' "$boot" | LC_ALL=C grep -Eq '^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$' || return 1
    # Keep a placement-kit fingerprint rather than publishing the system's machine ID.
    machine=$(printf 'corten-placement/v1\n%s\n' "$machine" | sha256sum) || return 1
    printf '%s\n' "model $1" \
        "microcode $(awk -F': *' '/^microcode/ { print $2; exit }' /proc/cpuinfo)" \
        "kernel $(uname -r)" \
        "os $([ -f /etc/os-release ] && . /etc/os-release && echo "$PRETTY_NAME")" \
        "machine-id ${machine%% *}" "boot-id $boot"
}
if [ "$#" -eq 1 ] && [ "$1" = --host-id ]; then
    record_host_id "$(cpu_model)" || { echo "run.sh: cannot record a valid machine and boot ID" >&2; exit 1; }
    exit 0
fi

RES=
finish() { # <exit code> <outcome: what>
    trap - EXIT INT TERM
    if [ -n "$RES" ] && [ -d "$RES" ]; then { echo "RUN-ENDED $2"; echo ALL-DONE; } >>"$RES/progress.log"; fi
    echo "RUN-ENDED $2"; echo ALL-DONE
    exit "$1"
}
trap 'st=$?; finish $st "unexpected-exit: run.sh stopped with status $st before its end (see the lines above)"' EXIT
trap 'finish 130 "killed: run.sh got INT"' INT
trap 'finish 143 "killed: run.sh got TERM"' TERM
[ $# -eq 1 ] && [ -f "$1/plan/resolved.sh" ] || finish 2 "refused: usage: run.sh <work dir>   (after plan.mjs and build.sh)"
unset PADS_HEAD PHASE_MODEL PHASE_SHA SPLIT_HOSTS
. "$1/plan/resolved.sh"
K_LABEL="$K placements"
[ -z "${PADS_HEAD:-}" ] || K_LABEL="$K balanced-phase blocks ($((4 * K)) placements per comparison)"
B=$WORK/bin; PL=$WORK/plan
[ -z "$(ls -A "$WORK/results" 2>/dev/null)" ] || finish 1 "refused: $WORK/results already holds a run's results, and a part is run once: no placement is rerun, replaced or dropped for its result. Keep them; only results whose progress.log has no 'turns start' line turned nothing"
[ "$(cat "$B/built-for.txt" 2>/dev/null)" = "plan $PLAN_SHA inputs $INPUTS_SHA part $PART workload $W K $K dry $DRY" ] || finish 1 "refused: bin/ was built for '$(cat "$B/built-for.txt" 2>/dev/null)', not this plan's part $PART, workload $W, K $K and inputs: run build.sh"
[ "$(sha256sum "$PL/plan.json" | cut -d' ' -f1)" = "$PLAN_SHA" ] || finish 1 "refused: plan/plan.json is not the plan plan.mjs resolved"
[ "$(sha256sum "$PL/inputs.sha256" | cut -d' ' -f1)" = "$INPUTS_SHA" ] || finish 1 "refused: plan/inputs.sha256 is not the list plan.mjs wrote"
command -v timeout >/dev/null || finish 1 "refused: no timeout command (coreutils) to bound a placement"
model=$(cpu_model)
if [ "${SPLIT_HOSTS:-0}" = 1 ]; then
    [ -n "$CPU_MODEL" ] && [ "$model" = "$CPU_MODEL" ] || finish 1 "refused: this host's CPU is '$model', not the split plan's exact CPU model '$CPU_MODEL'"
else
    [ -z "$CPU_MODEL" ] || case "$model" in *"$CPU_MODEL"*) ;; *) finish 1 "refused: this host's CPU is '$model', not the plan's '$CPU_MODEL'" ;; esac
fi
[ -z "$SIZED_MODEL" ] || [ "$model" = "$SIZED_MODEL" ] || finish 1 "refused: this host's CPU is '$model', and K was checked from an A/A read on '$SIZED_MODEL': an A/A sizes a run on its own setup"
if [ "$DRY" = 0 ] && [ -n "${PADS_HEAD:-}" ]; then
    [ -n "${PHASE_SHA:-}" ] && [ "$(sha256sum "$PL/resolved.json" | cut -d' ' -f1)" = "$PHASE_SHA" ] || finish 1 "refused: no unchanged balanced-phase admission from plan.mjs"
    [ "$model" = "${PHASE_MODEL:-}" ] || finish 1 "refused: this host's CPU is '$model', not the qualifying ordinary pilot's '${PHASE_MODEL:-}'"
fi
# A combined mask can silently lose a CPU outside the host's allowed set.
for c in $(echo "$CPU_SERVER,$CPU_LOAD" | tr ',' ' ') $CPU_DRIVER; do
    taskset -c "$c" true 2>/dev/null && continue
    case $CPU_SERVER in
        *,*) finish 1 "refused: $W unavailable: no CPU $c to pin to" ;;
        *)   finish 1 "refused: no CPU $c to pin to" ;;
    esac
done
host_id=$(record_host_id "$model") || finish 1 "refused: cannot record a valid machine and boot ID"
RES=$WORK/results
mkdir -p "$RES"
[ ! -f "$HOME/.cargo/env" ] || . "$HOME/.cargo/env"
RUN_ID=sealed-v1-$(cat /proc/sys/kernel/random/uuid) || finish 1 "refused: cannot generate this run's id"
(set -C; printf '%s\n' "$RUN_ID" >"$RES/run-id") || finish 1 "refused: cannot record this run's id"
[ "$DRY" = 0 ] || echo "DRY RUN: K=$K, R=$R, $TURN s turns; a test of the scripts, read for nothing" >"$RES/DRYRUN"
cp -R "$PL" "$RES/plan"
say() { echo "$*" | tee -a "$RES/progress.log"; }

printf '%s\n' "$host_id" >"$RES/host-id.txt" || finish 1 "refused: cannot save results/host-id.txt"

# The counters, counted for a process that is attached to as a turn's server is, all at 100%.
pf=$RES/preflight; mkdir -p "$pf"
ok=1
taskset -c "$CPU_SERVER" sh -c 'i=0; while [ $i -lt 3000000 ]; do i=$((i + 1)); done' &
busy=$!
perf stat -x, -e "$EVENTS" -p $busy -o "$pf/counts.perf" -- sleep 1 >/dev/null 2>&1 || ok=0
kill $busy 2>/dev/null; wait $busy 2>/dev/null
for e in $(echo "$EVENTS" | tr ',' ' '); do
    awk -F, -v e="$e" 'BEGIN { n = e; sub(/:u$/, "", n) } ($3 == e || $3 == n) && $1 ~ /^[0-9]+$/ && $1 + 0 > 0 && $5 + 0 >= 100 { ok++ } END { exit ok != 1 }' "$pf/counts.perf" 2>/dev/null || ok=0
done
[ $ok = 1 ] || { cat "$pf/counts.perf" 2>/dev/null; finish 1 "perf-preflight-failed: perf cannot count $EVENTS, each above zero and at 100%, here (results/preflight/counts.perf)"; }

# What build.sh checked, in the results before any turn, so a report has it whatever happens later.
cp "$B/sha256.txt" "$B/built-for.txt" "$RES/" || finish 1 "refused: could not save the build's identity"
mkdir -p "$RES/layout" "$RES/maps" && cp "$B"/layout/*.txt "$RES/layout/"
for s in $SIDES; do
    cp "$B/record-$s.json" "$RES/"; cp "$WORK/maps/$s.map.gz" "$RES/maps/"; cp "$WORK/capture/$s/args.json" "$RES/link-$s.json"; cp "$WORK/build-$s.env" "$RES/"
done
[ ! -f "$B/second-pads.txt" ] || { cp "$B/second-pads.txt" "$RES/"; cp "$WORK/maps/placements.sha256" "$RES/maps/"; }
[ ! -f "$B/link-orders.txt" ] || cp "$B/link-orders.txt" "$RES/"
# The probe's source as build.sh built it, beside the request script and the expected answer in
# plan/: the files the plan names by path, still what plan.mjs listed.
sed -n 's/^[0-9a-f]*  \(probe\/.*\)$/\1/p' "$PL/inputs.sha256" | while IFS= read -r f; do mkdir -p "$RES/$(dirname "$f")"; cp "$WORK/$f" "$RES/$f"; done
(cd "$RES" && sha256sum --quiet -c plan/inputs.sha256) >"$RES/inputs-check.txt" 2>&1 || { cat "$RES/inputs-check.txt"; finish 1 "refused: the probe as built, the request script or the expected answer is not what plan.mjs resolved (plan/inputs.sha256)"; }
cargo_configs() { # the files cargo reads from the directories above the probe's copy and from its home
    d=$WORK
    while :; do
        for f in "$d/.cargo/config.toml" "$d/.cargo/config"; do [ ! -e "$f" ] || echo "$f"; done
        [ "$d" != / ] || break
        d=$(dirname "$d")
    done
    for f in "${CARGO_HOME:-$HOME/.cargo}/config.toml" "${CARGO_HOME:-$HOME/.cargo}/config"; do [ ! -e "$f" ] || echo "$f"; done
}
{ date -u; lscpu; echo; grep -H . /sys/devices/system/cpu/cpu*/topology/thread_siblings_list; echo
  echo "perf_event_paranoid $(cat /proc/sys/kernel/perf_event_paranoid) nmi_watchdog $(cat /proc/sys/kernel/nmi_watchdog 2>/dev/null) randomize_va_space $(cat /proc/sys/kernel/randomize_va_space) (runs as $(id -un))"
  echo "os: $([ -f /etc/os-release ] && . /etc/os-release && echo "$PRETTY_NAME"); kernel $(uname -r)"
  RUSTUP_TOOLCHAIN="$TOOLCHAIN" rustc -vV; perf version 2>/dev/null; wrk -v 2>&1 | head -1; as --version | head -1; cc --version | head -1; curl --version | head -1; node --version
  echo "base .comment: $(readelf -p .comment "$B/base" 2>/dev/null | sed -n 's/^ *\[ *[0-9a-f]*\] *//p' | paste -sd';' -)"
  echo "base $BASE"; case " $SIDES " in *" head "*) echo "head $HEAD" ;; esac
  echo "started as: $START"
  echo "every server's environment is PATH=$PATH, HOME=$HOME, PORT and BIN alone (env -i), with what that command sets (verify/server-env.txt); each build's is build-<side>.env"
  echo "cargo's config files outside the probe, as they are now (cargo reads them in a build; the kit neither lists nor checks them): $(cargo_configs | paste -sd' ' - | sed 's/^$/none/')"
  echo "plan $PLAN_SHA, inputs $INPUTS_SHA: part $PART, workload $W, K=$K_LABEL, R=$R recorded pairs each after 1 unrecorded, $TURN s turns, wrk -t$WRK_T -c$WRK_C, $EVENTS"
  echo "every turn on a fresh start; server CPU $CPU_SERVER, wrk CPUs $CPU_LOAD, driver and perf CPU $CPU_DRIVER; a placement's time limit $PLACEMENT_SECONDS s"
  echo "run $RUN_ID"
  [ "$DRY" = 0 ] || echo "DRY RUN: read for nothing"; } >"$RES/host.txt" 2>&1
( cd "$KIT" && find . -type f | LC_ALL=C sort | xargs sha256sum && sha256sum ../request-cost/requests.mjs ) >"$RES/kit-sha256.txt"
cp "$PL/schedule.txt" "$RES/schedule.txt"
export KIT START REQ_PATH STATUS EVENTS CPU_SERVER CPU_LOAD WRK_T WRK_C TURN EXPECT PORT_A PORT_B
export HEADERS="$PL/headers.txt" SCRIPT="$PL/request.lua" MASK_JSON="$PL/mask.json" WARMUP=1
export PLACEMENT_PLAN="$PL/plan.json"
nth() { echo "$2" | cut -d' ' -f"$1"; }
check_binary() { # <binary name> <saved digest>
    if binary_sum=$(sha256sum <"$B/$1") && [ "${binary_sum%% *}" = "$2" ]; then return 0; fi
    printf '%s: build digest mismatch or binary unreadable\n' "$1" >&2
    return 1
}

# one <comparison> <i> <out dir> <seq>: placement i of a comparison, stopped after the plan's
# time limit (timeout signals turns.sh's whole process group, its servers, perf and wrk included,
# TERM and 30 s later KILL)
one() {
    p=$(nth "$2" "$PADS_P"); q=$(nth "$2" "$PADS_Q")
    case $1 in
        pilot-$W|aa-$W) A=base-p$p; Bn=base-p$q; expect= ;;
        change-$W) hp=${PADS_HEAD:+$q}; A=base-p$p; Bn=head-p${hp:-$p}; expect=$EXPECT ;;
        *) echo "no comparison $1" >&2; return 1 ;;
    esac
    a_sha=$(awk -v name="$A" '$1 == name { print $2 }' "$RES/sha256.txt") || return 1
    b_sha=$(awk -v name="$Bn" '$1 == name { print $2 }' "$RES/sha256.txt") || return 1
    check_binary "$A" "$a_sha" && check_binary "$Bn" "$b_sha" || return 1
    mkdir -p "$3" || return 1
    scope=$(printf '%s\n' "comparison $1 placement $2 workload $W" "A $A $a_sha" "B $Bn $b_sha" "run $RUN_ID" "plan $PLAN_SHA" "seq $4")
    printf '%s\nstarted %s\n' "$scope" "$(date -u +%FT%TZ)" >"$3/placement.txt" || return 1
    placement=$(printf '%s\n' "$scope" | sha256sum) || return 1
    placement=${placement%% *}
    EXPECT=$expect timeout -k 30 "$PLACEMENT_SECONDS" taskset -c "$CPU_DRIVER" sh "$KIT/turns.sh" "$3" "$W" "$R" "$B/$A" "$B/$Bn" --placement "$placement"
    rc=$?
    if [ "$rc" -ne 0 ]; then
        case $rc in 124|137) echo "$1 p$2: stopped after $PLACEMENT_SECONDS s (timeout, exit $rc)" >&2;; esac
        for log in "$3"/turn-*.perf.tools.log; do
            [ ! -s "$log" ] || printf 'Turn failure and cleanup details: %s\n' "$log" >&2
        done
        return 1
    fi
    check_binary "$A" "$a_sha" && check_binary "$Bn" "$b_sha" || return 1
    # Every recorded turn left its row: 2 a pair, after the header.
    [ "$(( $(wc -l <"$3/counts-$W.csv") - 1 ))" = $((2 * R)) ] || { echo "$1 p$2: counts-$W.csv does not hold $((2 * R)) turns" >&2; return 1; }
    answer=$(sed -n '8s/^answers sha256 //p' "$3/placement.txt") || return 1
    [ "${#answer}" -eq 64 ] || return 1
    csv=$(sha256sum <"$3/counts-$W.csv") || return 1
    counts=$(printf 'placement-counts/v1\n%s\n%s\n%s\n' "$placement" "$answer" "${csv%% *}" | sha256sum) || return 1
    printf 'counts sha256 %s\nended %s\n' "${counts%% *}" "$(date -u +%FT%TZ)" >>"$3/placement.txt"
}

say "== run $RUN_ID: $PART $W, plan $PLAN_SHA; verify start $(date -u +%T)"
sh "$KIT/verify.sh" "$WORK" "$RES/verify" "$RUN_ID" >"$RES/verify.log" 2>&1 || { tail -20 "$RES/verify.log"; finish 1 "verify-failed: a placement does not answer as its unpadded binary, or the plan's mask does not hold (results/verify.log)"; }
tail -1 "$RES/verify.log" | tee -a "$RES/progress.log"
say "== turns start $(date -u +%T); $(( $(wc -l <"$RES/schedule.txt") )) placements to run"
FAILED=
while read -r seq c i; do
    name=p$(printf %03d "$i")
    if one "$c" "$i" "$RES/$c/$name" "$seq" >>"$RES/run.log" 2>&1 </dev/null; then say "$seq $c $name ok $(date -u +%T)"; else say "$seq $c $name FAILED $(date -u +%T)"; tail -15 "$RES/run.log"; FAILED="$FAILED $c:$name"; fi
done <"$RES/schedule.txt"
say "failed (their comparison has no bound; nothing is run again):${FAILED:- none}"
rm -f "$RES/report.json"
node "$KIT/report.mjs" "$RES" >"$RES/report.md" 2>"$RES/report.err"
rc=$?
case $rc in
    0) out="complete: every comparison complete; results/report.md" ;;
    1) out="incomplete: a comparison without all its placements has no bound; results/report.md" ;;
    2) out="report-refused: report.mjs refused the results (results/report.md lists why)" ;;
    *) out="report-crashed: report.mjs exit $rc: $(head -c 300 "$RES/report.err" | tr '\n' ' ')" ;;
esac
[ $rc = 0 ] && finish 0 "$out"
finish 1 "$out"
