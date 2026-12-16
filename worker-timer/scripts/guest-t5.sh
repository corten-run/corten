#!/usr/bin/env bash
# time-one-way run 5 guest: a screen of the worker timer's variants (with perf syscall counts), idle and low-load wakes, then A/B of the candidate(s) against Corten main through the stock benchmark.sh at
# one placement (place.txt), the arms' order rotated each round. Every arm is the arena entry built off
# the guest (per_core, PGO, fat LTO) as arena-ot:<tag>. arms.txt ("<tag> <profile>...") runs every round
# (rounds.txt rounds); once.txt ("<tag> <profile>") runs once after the rounds, in its order.
set -euo pipefail
cd /root/prof
export LC_ALL=C TZ=UTC S_TIME_FORMAT=ISO DEBIAN_FRONTEND=noninteractive
: "${H2H_DEADLINE:?}"
mkdir -p out
exec > >(tee -a out/guest.log) 2>&1
trap 'echo "guest exit $? $(date -uIs)"' EXIT
cloud-init status --wait || test $? = 2
apt-get -q update
apt-get -qy install docker.io nftables sysstat jq sudo curl
apt-get -qy install "linux-tools-$(uname -r)" linux-tools-common || echo "perf not installed"
EVENTS=""
for e in context-switches raw_syscalls:sys_enter syscalls:sys_enter_timerfd_settime syscalls:sys_enter_epoll_wait syscalls:sys_enter_epoll_pwait syscalls:sys_enter_epoll_pwait2; do
  if perf stat -e "$e" -- true >/dev/null 2>&1; then EVENTS="${EVENTS:+$EVENTS,}$e"; fi
done
echo "perf events: ${EVENTS:-none}" | tee out/perf-events.txt
nft add table inet arena
nft 'add chain inet arena guard { type filter hook prerouting priority -310; policy accept; }'
nft 'add rule inet arena guard iifname != "lo" tcp dport { 8080, 8081, 8082, 8443, 9000 } drop'
systemctl start docker
uname -a > out/kernel.txt
lscpu > out/lscpu.txt
sysctl kernel.io_uring_disabled > out/io_uring_sysctl.txt 2>&1 || true
sha256sum -c staged.sha256
docker load -i images.tar.gz
for f in arm-*.tar; do docker load -i "$f"; done
id=$(docker create --label agent.owner=claude --label agent.task=time "arena-h2h-039445:gcannon")
docker cp "$id:/usr/local/bin/gcannon" /usr/local/bin/gcannon
docker cp "$id:/usr/lib/liburing.so.2.9" /usr/local/lib/liburing.so.2.9
docker rm -v "$id"
ldconfig
gcannon --version > out/generators.txt 2>&1 || true
mkdir arena; tar -xf harness.tar -C arena
cd arena
# Screen first: gcannon at 1,024/4,096/16,000 on 32 server CPUs, arms in screen.txt ("<label> <image> <env...>"),
# ending by SCREEN_END; then the real-app screen (heartbeats and timeouts); the loopback MTU is put back after.
SCREEN_END=$(( $(date +%s) + $(cat ../screen-minutes.txt) * 60 ))
mkdir -p ../out/screen ../out/wakes
(
mk() { # mk <label> <image> <env...>
  local label=$1 image=$2; shift 2
  { echo "FROM arena-ot:$image"; for kv in "$@"; do echo "ENV ${kv%%=*}=${kv#*=}"; done; } | docker build -q --label agent.owner=claude --label agent.task=time -t "arena-ot:s-$label" - >/dev/null
}
while read -r label image envs; do
  # shellcheck disable=SC2086
  mk "$label" "$image" $envs
  echo "$label $image $envs $(docker image inspect -f '{{index .Config.Labels "corten.rev"}} {{index .Config.Labels "entry"}}' "arena-ot:$image")" >> ../out/screen-images.txt
done < ../screen.txt
ulimit -n 1048576 || ulimit -n "$(ulimit -Hn)"
SERVER_CPUS=0-31 CLIENT_CPUS=32-63 THREADS=32
ip link set lo mtu 1500
printf 'GET /timeout/10 HTTP/1.1\r\nHost: localhost:8080\r\n\r\n' > ../timeout.raw
printf 'GET /timeout-ok/10 HTTP/1.1\r\nHost: localhost:8080\r\n\r\n' > ../timeout-ok.raw
name=ot
start() { # start <label>
  docker rm -f -v "$name" >/dev/null 2>&1 || true
  docker run -d --name "$name" --label agent.owner=claude --label agent.task=time --network host \
    --security-opt seccomp=unconfined --ulimit memlock=-1:-1 --ulimit nofile=1048576:1048576 \
    -v "$PWD/data/dataset.json:/data/dataset.json:ro" -v "$PWD/data/static:/data/static:ro" -v "$PWD/certs:/certs:ro" \
    --cpuset-cpus="$SERVER_CPUS" "arena-ot:s-$1" >/dev/null
  local try
  for try in $(seq 90); do curl -fsS -o /dev/null 'http://127.0.0.1:8080/baseline11?a=1&b=2' && break; sleep 1; done
  curl -fsS -o /dev/null http://127.0.0.1:8080/delay/1
  pid=$(docker inspect -f '{{.State.Pid}}' "$name")
  cgrel=$(cut -d: -f3- "/proc/$pid/cgroup" | sed 's#^/##')
}
sched() { for t in /proc/$pid/task/*; do printf '%s %s %s %s\n' "${t##*/}" "$(cat "$t/comm")" "$(cat "$t/schedstat")" "$(awk '/ctxt_switches/{printf "%s ", $2}' "$t/status")"; done; }
cpu() { awk '/^usage_usec/{print $2}' "/sys/fs/cgroup/$cgrel/cpu.stat"; }
gc() { taskset -c "$CLIENT_CPUS" env LD_LIBRARY_PATH=/usr/lib gcannon http://localhost:8080 --raw "$3" -c "$1" -t "$THREADS" -p 1 -d "${2}s"; }
probe() { curl -fsS "http://127.0.0.1:8080/probe/stats?reset=$1" 2>/dev/null || echo '{}'; }
load() { # load <dir> <name> <conns> <raw>
  local d=$1 n=$2 c=$3 raw=$4
  gc "$c" 3 "$raw" > "$d/warm-$n.gcannon" 2>&1; sleep 4
  probe 1 > "$d/$n.probe0.json"
  sched > "$d/$n.sched0"; c0=$(cpu); t0=$(date +%s.%N)
  gc "$c" 8 "$raw" > "$d/$n.gcannon" 2>&1
  t1=$(date +%s.%N); c1=$(cpu); sched > "$d/$n.sched1"
  probe 1 > "$d/$n.probe.json"
  echo "$t0 $t1 $c0 $c1" > "$d/$n.cpu"
  echo "$d $n: $(grep -E '^ +Latency ' "$d/$n.gcannon" | tr -s ' ') | $(grep -E 'Throughput' "$d/$n.gcannon" | tr -s ' ')"
  sleep 4
}
mapfile -t ARMS < ../screen.txt
n=${#ARMS[@]}
for r in 1 2 3; do
  order=()
  for ((i = 0; i < n; i++)); do order+=("${ARMS[$(( (i + (r - 1) * 3) % n ))]}"); done
  if (( r % 2 == 0 )); then rev=(); for ((i = n - 1; i >= 0; i--)); do rev+=("${order[$i]}"); done; order=("${rev[@]}"); fi
  for line in "${order[@]}"; do
    read -r tag _ <<<"$line"
    if (( $(date +%s) + 100 > SCREEN_END )); then echo "skip r$r-$tag: screen time is up"; continue; fi
    d=../out/screen/r$r-$tag; mkdir -p "$d"
    start "$tag"
    echo "$line pid=$pid" > "$d/arm"
    for c in 1024 4096 16000; do load "$d" "L-$c" "$c" "$PWD/requests/async-delay.raw"; done
    # Counted apart from the measured runs, which tracing would slow: system calls and switches.
    if (( r == 1 )) && [[ -n "$EVENTS" ]]; then
      for c in 4096 16000; do
        gc "$c" 10 "$PWD/requests/async-delay.raw" > "$d/P-$c.gcannon" 2>&1 & g=$!; sleep 1
        perf stat -x, -e "$EVENTS" -C "$SERVER_CPUS" -o "$d/P-$c.perfstat" -- sleep 8 || true; wait "$g" || true; sleep 3
      done
    fi
    if (( r == 1 )) && [[ -n "$EVENTS" ]] && grep -qx "$tag" ../profile.txt; then
      gc 16000 14 "$PWD/requests/async-delay.raw" > /dev/null 2>&1 & g=$!; sleep 4
      perf record -q -F 499 -g -C "$SERVER_CPUS" -o "$d/perf.data" -- sleep 6 2>/dev/null || true; wait "$g" || true
      perf report -i "$d/perf.data" --stdio --no-children --sort dso,sym --percent-limit 0.4 2>/dev/null | grep -v '^#' | grep -v '^$' | head -150 > "$d/perf-16000.txt" || true
      rm -f "$d/perf.data"
    fi
    docker logs "$name" > "$d/server.log" 2>&1 || true
    docker rm -f -v "$name" >/dev/null
    sleep 3
  done
done
# Wakes: after a burst at 16,000 connections, 60 s idle, then 60 s at 64 connections; voluntary
# context switches of the server's threads (a worker blocking in epoll is one), arms alternated.
mapfile -t WAKES < ../wakes.txt
for r in 1 2; do
  for ((i = 0; i < ${#WAKES[@]}; i++)); do
    line=${WAKES[$(( (i + r - 1) % ${#WAKES[@]} ))]}
    read -r tag _ <<<"$line"
    d=../out/wakes/r$r-$tag; mkdir -p "$d"
    start "$tag"
    echo "$line pid=$pid" > "$d/arm"
    gc 16000 8 "$PWD/requests/async-delay.raw" > "$d/burst.gcannon" 2>&1; sleep 2
    sched > "$d/idle.sched0"; c0=$(cpu); t0=$(date +%s.%N); sleep 60; t1=$(date +%s.%N); c1=$(cpu); sched > "$d/idle.sched1"
    echo "$t0 $t1 $c0 $c1" > "$d/idle.cpu"
    sched > "$d/low.sched0"; c0=$(cpu); t0=$(date +%s.%N)
    gc 64 60 "$PWD/requests/async-delay.raw" > "$d/low.gcannon" 2>&1
    t1=$(date +%s.%N); c1=$(cpu); sched > "$d/low.sched1"
    echo "$t0 $t1 $c0 $c1" > "$d/low.cpu"
    echo "wakes r$r $tag done"
    docker logs "$name" > "$d/server.log" 2>&1 || true
    docker rm -f -v "$name" >/dev/null
    sleep 3
  done
done) || echo "screen returned $?"
ip link set lo mtu 65536
docker rm -f -v ot >/dev/null 2>&1 || true
cp scripts/lib/profiles.sh ../profiles.orig
docker image ls --format '{{.Repository}}:{{.Tag}} {{.ID}}' 'arena-ot' > ../out/images.txt
for t in $(awk '{print $1}' ../arms.txt); do docker image inspect -f "$t {{index .Config.Labels \"corten.rev\"}}" "arena-ot:$t"; done >> ../out/images.txt
cat ../out/images.txt
cat > frameworks/corten/build.sh <<'SH'
#!/bin/sh
set -eu
docker tag "${H2H_IMAGE:?}" httparena-corten
test "$(docker image inspect -f '{{.Id}}' httparena-corten)" = "$(docker image inspect -f '{{.Id}}' "${H2H_IMAGE}")"
SH
chmod +x frameworks/corten/build.sh
# place <name> <server cpus> <client cpus> <threads> <baseline conns> <async conns>: json-comp's two
# counts are scaled as baseline's.
place() {
 python3 - "$@" <<'PY'
import re, sys
from pathlib import Path
name, server, client, threads, base, asy = sys.argv[1:]
scale = int(base) / 4096
src = Path('../profiles.orig').read_text().splitlines(True); out = []; seen = set()
for line in src:
    m = re.match(r'    \[(baseline|async|limited-conn|json-comp)\]="1\|(\d+)\|0-31,64-95\|([\d,]+)\|([\w-]*)"', line)
    if m:
        if m[1] == 'async':
            conns = asy
        elif m[1] == 'json-comp':
            conns = ','.join(str(int(int(c) * scale)) for c in m[3].split(','))
        else:
            conns = base
        line = f'    [{m[1]}]="1|{m[2]}|{server}|{conns}|{m[4]}"\n'; seen.add(m[1])
    out.append(line)
assert seen == {'baseline', 'async', 'limited-conn', 'json-comp'}, seen
Path('scripts/lib/profiles.sh').write_text(''.join(out))
def expand(r):
    for part in r.split(','):
        a, _, b = part.partition('-'); yield from range(int(a), int(b or a) + 1)
Path('../out/placement.env').write_text(
    f'export PLACEMENT={name}\nexport SERVER_CPUS={server}\nexport GCANNON_CPUS={client}\n'
    f'export REPLICA_SERVER={",".join(map(str, expand(server)))}\nexport THREADS={threads}\nexport ASYNC_THREADS={threads}\n'
    f'export BASE_CONNS={base}\nexport ASYNC_CONNS={asy}\n')
PY
 source ../out/placement.env
 diff -u --label a/profiles.sh --label b/profiles.sh ../profiles.orig scripts/lib/profiles.sh > "../out/profiles-$1.patch" || true
 echo "placement $1: server $SERVER_CPUS client $GCANNON_CPUS threads $THREADS conns $BASE_CONNS/$ASYNC_CONNS"
}
# shellcheck disable=SC2086
place $(cat ../place.txt)
# The arms whose entry or connection differs from what the arena already validated.
for t in $(awk '$1 != "base6" {print $1}' ../arms.txt); do
 H2H_IMAGE="arena-ot:$t" bash scripts/validate.sh corten > "../out/validation-$t.log" 2>&1 || echo "validation $t returned nonzero"
 echo "$t: $(grep -E '=== Results|PASS|FAIL' "../out/validation-$t.log" | grep -c PASS) pass, $(grep -c FAIL "../out/validation-$t.log" || true) fail"
done
declare -A LAST=()
measure() { # measure <tag> <profile> <label>
 local tag=$1 profile=$2 label=$3 need now start sp
 now=$(date +%s); need=${LAST[$profile]:-240}; need=$(( need * 12 / 10 + 30 ))
 if (( now + need > H2H_DEADLINE )); then echo "skip $label: needs ~${need}s, $(( H2H_DEADLINE - now ))s left" | tee "../out/skipped-$label"; return 0; fi
 start=$now
 mkdir -p "../out/$label.spread"
 python3 -I ../spread.py "../out/$label.spread/spread.jsonl" "httparena-bench-corten" & sp=$!
 H2H_IMAGE="arena-ot:$tag" python3 -I ../observe.py "../out/$label" "httparena-bench-corten" bash scripts/benchmark.sh corten "$profile" --save || echo "benchmark $label nonzero; see exit"
 kill "$sp"; wait "$sp" 2>/dev/null || true
 mv "../out/$label.spread/spread.jsonl" "../out/$label/spread.jsonl"; rmdir "../out/$label.spread"
 cp ../out/placement.env "../out/$label/placement.env"
 echo "$tag" > "../out/$label/arm"
 if [[ -d results ]]; then mv results "../out/$label/results"; fi
 if [[ -d site/data/results ]]; then mkdir -p "../out/$label/site-results"; cp -a site/data/results/. "../out/$label/site-results/" || true; rm -rf site/data/results; fi
 LAST[$profile]=$(( $(date +%s) - start )); echo "$label took ${LAST[$profile]}s"
}
mapfile -t ARMS < ../arms.txt
n=${#ARMS[@]}
for r in $(seq "$(cat ../rounds.txt)"); do
 # Rotate the arms' order and reverse it on even rounds, so no arm always follows the same one.
 order=()
 for ((i = 0; i < n; i++)); do order+=("${ARMS[$(( (i + (r - 1) * 3) % n ))]}"); done
 if (( r % 2 == 0 )); then for ((i = n - 1; i >= 0; i--)); do rev+=("${order[$i]}"); done; order=("${rev[@]}"); unset rev; fi
 for line in "${order[@]}"; do
  read -r tag profiles <<<"$line"
  for p in $profiles; do measure "$tag" "$p" "r$r-$tag-$p"; done
 done
done
while read -r tag p; do measure "$tag" "$p" "once-$tag-$p"; done < ../once.txt
date -uIs > ../out/complete
