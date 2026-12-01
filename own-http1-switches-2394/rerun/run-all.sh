#!/bin/sh
# Start once after declaring the plan and after the first launcher has ended.
set -u
umask 077
export LC_ALL=C
ROOT=/root/cycles-switches-2
FIRST=/root/cycles-switches
REPO=$ROOT/repo
KIT=$REPO/bench/placement
PLAN=$ROOT/plan.json
BASE=c9f3d7c90e9d97751eb13f56a6bc09785ce618c2
HEAD=f370cc06f15f77453bd71af60b3951e6b61b2fba
PLANSHA=89a8d5685224d88f8e4ca9ff00bd3b252340681ccf7bee4259200346edc5e370
FIRSTSHA=d4c214f3083173ec426347c232fd613ca1ed97904983021325133fc4ba02f59a
RUN=$ROOT/run/on
LOG=$ROOT/log
S=$LOG/status

now() { date -u +%FT%TZ; }
sum() { sha256sum <"$1" | cut -d' ' -f1; }
refuse() { printf 'run-all: %s\n' "$*" >&2; exit 2; }
host_fault() {
    printf 'HOST-FAULT %s: %s\nABORTED %s\n' "$(now)" "$*" "$(now)" >>"$S"
    printf 'run-all: host or apparatus fault: %s\n' "$*" >&2
    exit 3
}

unset DRYRUN DRY_K DRY_R DRY_TURN PROBE_OWN_HTTP1
[ ! -f "$HOME/.cargo/env" ] || . "$HOME/.cargo/env"

ports_free() {
    listeners=$(ss -ltnH) || return 1
    # The first launcher's inert completion listener on 9099 is not a measurement port.
    ! printf '%s\n' "$listeners" | grep -qE ':(18081|18082|18083)([[:space:]]|$)'
}
measurements_idle() {
    ports_free || return 1
    pgrep -x 'wrk|perf' >/dev/null
    [ "$?" -eq 1 ] || return 1
    pgrep -A -f '(^|[[:space:]/])(run-all|phase1|run|turns|verify|build|selftest)\.sh([[:space:]]|$)|(^|[[:space:]/])count-pairs\.mjs([[:space:]]|$)' >/dev/null
    [ "$?" -eq 1 ]
}
host_shape() {
    [ "$(id -u)" = 0 ] && [ "$(uname -m)" = x86_64 ] &&
    [ "$(uname -r)" = '6.12.117+deb13-amd64' ] && [ "$(getconf _NPROCESSORS_ONLN)" = 8 ] &&
    [ "$(sysctl -n kernel.nmi_watchdog)" = 0 ] && [ "$(sysctl -n kernel.perf_event_paranoid)" = 3 ] &&
    ( . /etc/os-release; [ "$ID:$VERSION_ID" = debian:13 ] ) &&
    grep -q 'Xeon(R) Platinum 8168' /proc/cpuinfo || return 1
    for cpu in 2 4 5 7; do
        taskset -c "$cpu" true && [ "$(cat "/sys/devices/system/cpu/cpu$cpu/topology/thread_siblings_list")" = "$cpu" ] || return 1
    done
}
quiet() {
    i=0
    while [ "$i" -lt 90 ] && pgrep -f '^sshd(-session)?: .*@' >/dev/null; do sleep 10; i=$((i + 1)); done
    pgrep -f '^sshd(-session)?: .*@' >/dev/null
    [ "$?" -eq 1 ] || host_fault "$1: SSH sessions did not end or could not be checked"
    printf '%s: waited %s s for SSH sessions to end\n' "$1" "$((i * 10))" >>"$S"
    if systemctl is-active --quiet apt-daily.service apt-daily-upgrade.service || pgrep -x 'apt|apt-get|dpkg' >/dev/null || pgrep -f '^(/usr/bin/python3 )?/usr/bin/unattended-upgrade([[:space:]]|$)' >/dev/null; then
        host_fault "$1: package maintenance active"
    fi
    measurements_idle || host_fault "$1: measurement ports or processes are busy or could not be checked"
    host_shape || host_fault "$1: host shape, affinity or perf settings differ from the declaration"
}

prepare() {
    quiet prepare
    rustup run 1.100.0 rustc --version >"$LOG/toolchain.out" 2>&1 || host_fault 'the existing Rust 1.100.0 toolchain is not usable'
    # Separate checkout so the first run's checkout, probe and evidence stay untouched.
    (
        git init -q "$REPO" &&
        git -C "$REPO" fetch --no-tags --depth=1 https://github.com/corten-run/corten.git "$BASE" "$HEAD" &&
        git -C "$REPO" branch benchmark-input "$HEAD" &&
        git -C "$REPO" checkout -q --detach "$BASE" &&
        git -C "$REPO" diff --exit-code "$BASE" "$HEAD" -- bench/placement bench/request-cost/probe bench/request-cost/requests.mjs &&
        cp -R "$REPO/bench/request-cost/probe" "$ROOT/probe"
    ) >"$LOG/prepare.out" 2>&1 </dev/null || host_fault 'could not fetch the pinned trees or stage the unchanged probe'
    node "$KIT/plan.mjs" "$PLAN" >"$LOG/declaration.out" 2>&1 </dev/null || host_fault 'plan validation failed'
    {
        printf 'model %s\n' "$(awk -F': *' '/^model name/ { print $2; exit }' /proc/cpuinfo)"
        printf 'microcode %s\n' "$(awk -F': *' '/^microcode/ { print $2; exit }' /proc/cpuinfo)"
        printf 'kernel %s\n' "$(uname -r)"
        printf 'os %s\n' "$(. /etc/os-release; echo "$PRETTY_NAME")"
    } >"$LOG/host-id.txt" || host_fault 'could not record current host identity'
}

resolve_part() { # workload, numeric K, first pilot run ID, original inputs-list SHA-256
    label=on-$1-gated
    work=$RUN/$1-gated
    pilot=$FIRST/run/on/$1-pilot/results
    [ "$(cat "$pilot/run-id")" = "$3" ] && [ "$(sum "$pilot/plan/plan.json")" = "$FIRSTSHA" ] || host_fault "$label: wrong or missing prior pilot"
    cmp -s "$pilot/host-id.txt" "$LOG/host-id.txt" || host_fault "$label: current host model, microcode, kernel or OS does not match the pilot"
    taskset -c 7 node "$KIT/plan.mjs" "$PLAN" gated "$1" "$work" --sized-from "$pilot" >"$LOG/$label.plan.out" 2>&1 </dev/null
    rc=$?
    printf '%s: plan exit %s %s\n' "$label" "$rc" "$(now)" >>"$S"
    [ "$rc" -eq 0 ] || host_fault "$label: old pilot could not size this gated part; see plan log"
    [ "$(sum "$work/plan/inputs.sha256")" = "$4" ] && [ "$(sum "$work/plan/plan.json")" = "$PLANSHA" ] || host_fault "$label: sealed inputs differ from the declaration"
    node -e '
        const [file, w, k, id, base, head] = process.argv.slice(1);
        const p = require(file);
        if (p.dry !== null || p.part !== "gated" || p.workload !== w ||
            p.base !== base || p.head !== head || p.K !== Number(k) ||
            p.sized?.K !== p.K || p.sized?.from !== id ||
            p.schedule?.length !== 2 * p.K) process.exit(1);
    ' "$work/plan/resolved.json" "$1" "$2" "$3" "$BASE" "$HEAD" || host_fault "$label: not the declared non-dry schedule and pilot"
}

run_part() {
    label=on-$1-gated
    work=$RUN/$1-gated
    quiet "before $label build"
    sh "$KIT/build.sh" "$work" >"$LOG/$label.build.out" 2>&1 </dev/null
    rc=$?
    printf '%s: build exit %s %s: %s\n' "$label" "$rc" "$(now)" "$(tail -n 1 "$LOG/$label.build.out" | cut -c1-200)" >>"$S"
    case $rc in
        0) ;;
        3) printf '%s: build refused; unread\n' "$label" >>"$S"; return 0 ;;
        *) host_fault "$label: build apparatus failed" ;;
    esac
    quiet "before $label run"
    printf '%s: run start %s\n' "$label" "$(now)" >>"$S"
    sh "$KIT/run.sh" "$work" >"$work/run.out" 2>&1 </dev/null
    rc=$?
    ended=$(grep '^RUN-ENDED ' "$work/run.out" | tail -n 1)
    printf '%s: run exit %s %s: %s\n' "$label" "$rc" "$(now)" "$(printf '%s' "$ended" | cut -c1-200)" >>"$S"
    if [ "$rc" -eq 0 ] && [ "${ended#RUN-ENDED complete:}" != "$ended" ]; then
        [ -s "$work/results/report.md" ] && [ -s "$work/results/report.json" ] || host_fault "$label: completed without reports"
        return 0
    fi
    case $ended in
        'RUN-ENDED incomplete:'*|'RUN-ENDED verify-failed:'*|'RUN-ENDED report-refused:'*)
            measurements_idle || host_fault "$label: measurement process or port left busy"
            if grep -Eqi 'address already in use|no space left on device|read-only file system|input/output error|taskset: failed|stopping .*failed or is unconfirmed' "$work/run.out" "$work/results/run.log" "$work/results/verify.log" 2>/dev/null; then
                host_fault "$label: host or teardown failure recorded by the kit"
            fi
            printf '%s: gated part did not complete; keep all evidence\n' "$label" >>"$S"
            ;;
        *) host_fault "$label: ${ended:-kit stopped without a terminal status}" ;;
    esac
}

[ "$#" -eq 0 ] || refuse 'usage: run-all.sh'
cd "$ROOT" || refuse 'new root does not exist'
case $(tail -n 1 "$FIRST/log/status" 2>/dev/null) in
    'ALL-ENDED '*) ;;
    *) refuse 'first launcher has not recorded ALL-ENDED; do not start' ;;
esac
measurements_idle || refuse 'measurement ports or processes are busy or could not be checked'
[ "$(sum "$PLAN")" = "$PLANSHA" ] || refuse 'plan differs from the declaration'
exec 9>"$ROOT/launch.lock"
flock -n 9 || refuse 'another rerun launcher holds the lock'
[ ! -e "$ROOT/repo" ] && [ ! -e "$ROOT/probe" ] && [ ! -e "$ROOT/run" ] || refuse 'already prepared or started here'
mkdir "$LOG" || refuse 'could not reserve log directory (already started?)'
printf 'asked %s\n' "$(now)" >"$S" || refuse 'could not write status'
trap 'host_fault "launcher interrupted"' INT TERM
mkdir -p "$RUN" || host_fault 'could not create gated run directory'
prepare
printf 'PLAN-STARTED on %s\n' "$(now)" >>"$S"
resolve_part pipeline 42 46129da9-2d91-4af1-9c68-60d04651562a 6f65fb4c1101183c9087d09c6ec0bd7ef20d070b04dea12b6290cd27350cd0dd
resolve_part get 51 1a99bd5d-1e99-4952-b171-06294bca045e 17917e16b0a4fbb748926693965b9e8afa397bb0114a206a117f3c00c791a8ba
resolve_part post 49 bf86535b-78b6-4c74-8ea1-42b25e8684b9 d00bb3217fbbe5a396ccbee60054c9b119ebe42fe97033cdd0501585c78f009b
for w in pipeline get post; do run_part "$w"; done
printf 'PLAN-ENDED on %s\nALL-ENDED %s\n' "$(now)" "$(now)" >>"$S"
