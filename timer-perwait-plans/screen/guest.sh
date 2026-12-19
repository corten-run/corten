#!/usr/bin/env bash
# timer-perwait guest, screen run (one c-8 droplet). timer-diag's screen guest with this lane's
# arms. Measured arms (each the arena entry, PGO), named in arms.txt beside this script:
#   m     Corten main 67df237c33 (before #3366); tokio::time::sleep
#   main  Corten main 3fcc18ca9f (with #3366's corten::time); corten::time::sleep
#   ha    main, and a worker's waits filed by timer step, one clock read a wait (this lane's
#         first commit, 4e0e021c53)
#   head  ha, and a worker that has not looked at its queue for 1 ms looks as a wait is queued
#         (this lane's head, 4e6528ff62)
#   hfx   head, and timer-diag's FX: the worker's I/O driver ends due waits in place, and a busy
#         worker's driver looks at the queue at its next read of I/O (an eventfd it writes) while
#         a wait is due within 1 ms, setting no timer
# Phases: validation (validate.sh: baseline, limited-conn, async, json), answers, alternating rounds
# of baseline and json at the arena's density and async at 500..16,000 connections. Profiles' gcannon
# arguments, docker flags and host tuning are timer-diag's.
set -euo pipefail
cd /root/up
export LC_ALL=C TZ=UTC DEBIAN_FRONTEND=noninteractive
: "${UP_DEADLINE:?}"   # epoch seconds after which no new run may start
ROUNDS=${ROUNDS:-10}
TAG=timer-perwait
LABELS=(--label agent.owner=claude --label agent.task=timer-perwait)
mkdir -p out/runs out/answers
exec > >(tee -a out/guest.log) 2>&1
trap 'echo "guest exit $? $(date -uIs)"' EXIT
read -r -a ARMS < <(tr -d '\r' < arms.txt)
echo "arms: ${ARMS[*]}"
if [ ! -f out/setup-done ]; then
cloud-init status --wait || test $? = 2
apt-get -q update > out/apt.log 2>&1
apt-get -qy install docker.io nftables jq python3 sysstat >> out/apt.log 2>&1
apt-get -qy install "linux-tools-$(uname -r)" linux-tools-common >> out/apt.log 2>&1 || echo "perf packages did not install"
sysctl -w kernel.perf_event_paranoid=-1 > /dev/null 2>&1 || true
[ -d /sys/kernel/tracing/events ] || mount -t tracefs nodev /sys/kernel/tracing 2>/dev/null || true
nft add table inet arena
nft 'add chain inet arena guard { type filter hook prerouting priority -310; policy accept; }'
nft 'add rule inet arena guard iifname != "lo" tcp dport { 8080, 8081, 8082, 8443, 9000 } drop'
nft list table inet arena > out/firewall.txt
systemctl start docker
docker version > out/docker-version.txt 2>&1
uname -a > out/kernel.txt
lscpu > out/lscpu.txt
lscpu -e > out/cpus.txt
cat /proc/meminfo > out/meminfo.txt
for c in /sys/devices/system/cpu/cpu[0-9]*; do printf '%s %s\n' "${c##*/}" "$(cat "$c/topology/thread_siblings_list")"; done | sort -V > out/siblings.txt
sha256sum -c staged.sha256
docker load -i images.tar.gz
for a in "${ARMS[@]}" gcannon; do docker image inspect --format "{{.RepoTags}} {{.Id}}" "$TAG:$a"; done > out/images.txt
for a in "${ARMS[@]}"; do docker run --rm "${LABELS[@]}" --entrypoint cat "$TAG:$a" /server.lock > "out/server-$a.lock"; done
id=$(docker create "${LABELS[@]}" $TAG:gcannon)
docker cp "$id:/usr/local/bin/gcannon" /usr/local/bin/gcannon
docker cp "$id:/usr/lib/liburing.so.2.9" /usr/local/lib/liburing.so.2.9
docker rm -v "$id"
ln -sf liburing.so.2.9 /usr/local/lib/liburing.so.2
ldconfig
gcannon --version > out/gcannon-version.txt 2>&1 || true
mkdir -p arena; tar -xf harness.tar -C arena
fi
# The arena's host tuning (scripts/lib/system.sh: system_tune).
for g in /sys/devices/system/cpu/cpu*/cpufreq/scaling_governor; do [ -w "$g" ] && echo performance > "$g" || true; done
sysctl -w net.core.somaxconn=65535 net.ipv4.tcp_max_syn_backlog=65535 net.core.netdev_max_backlog=65535 \
 net.ipv4.ip_local_port_range='1024 65535' net.ipv4.tcp_max_tw_buckets=131072 net.ipv4.tcp_tw_reuse=1 \
 net.ipv4.ip_local_reserved_ports='5432,6379,8080,8081,8082,8443,9090' net.core.rmem_max=7500000 net.core.wmem_max=7500000 > out/sysctl.txt
ip link set lo mtu 1500
ulimit -n 1048576
# Server: the first half of the cores with their SMT siblings; load generator: the rest (the arena's split).
python3 - <<'PY'
from pathlib import Path
import os
cores = sorted(os.sched_getaffinity(0))
groups = sorted({tuple(sorted(int(x) for part in Path(f'/sys/devices/system/cpu/cpu{c}/topology/thread_siblings_list').read_text().strip().split(',') for x in (range(int(part.split('-')[0]), int(part.split('-')[-1]) + 1)))) for c in cores})
server = sorted(n for g in groups[:len(groups) // 2] for n in g)
client = sorted(set(cores) - set(server))
Path('out/placement.env').write_text(f"SERVER={','.join(map(str, server))}\nCLIENT={','.join(map(str, client))}\nCLIENT_N={len(client)}\nSERVER_N={len(server)}\n")
PY
source out/placement.env
cat out/placement.env
R=/root/up/arena/requests
S=/root/up/arena/scripts
taskset -c "$CLIENT" python3 "$S/json_bodies.py" --ensure "$R/json" > out/json-corpus.txt 2>&1
touch out/setup-done

# The arena's connections per server CPU (64 CPUs there): baseline and json 4096 (64 a CPU), async
# 32000 (500 a CPU), so 2,000 here at 4 server CPUs; the async steps are 500, 2,000, 4,000, 8,000 and
# 16,000. gcannon threads = generator CPUs, as THREADS=64 on the arena's 64.
PER=$(( SERVER_N ))
C_BASE=$(( 64 * PER )); C_ASYNC=$(( 500 * PER ))
echo "connections: baseline/json $C_BASE, async arena density $C_ASYNC; steps a500 a2000 a4000 a8000 a16000" | tee out/connections.txt

start_arm() { # start_arm <arm>: start the arm as the arena's framework_start does and wait for it
 local arm=$1
 docker rm -f -v "st-$arm" > /dev/null 2>&1 || true
 docker run -d --name "st-$arm" "${LABELS[@]}" --network host \
  --security-opt seccomp=unconfined --ulimit memlock=-1:-1 --ulimit nofile=1048576:1048576 --cpuset-cpus "$SERVER" \
  -v /root/up/arena/data/dataset.json:/data/dataset.json:ro -v /root/up/arena/data/static:/data/static:ro \
  -v /root/up/arena/certs:/certs:ro "$TAG:$arm" > /dev/null
 for i in $(seq 1 100); do
  curl -s -m 1 -o /dev/null "http://127.0.0.1:8080/baseline11?a=1&b=1" && return 0
  sleep 0.1
 done
 echo "st-$arm did not answer"; docker logs --tail 20 "st-$arm"; return 1
}
stop_arm() { docker rm -f -v "st-$1" > /dev/null 2>&1 || true; }
cg_of() { echo "/sys/fs/cgroup/system.slice/docker-$(docker inspect -f '{{.Id}}' "st-$1").scope"; }
gc_args() { # gc_args <profile>: the arena's gcannon arguments (scripts/lib/tools/gcannon.sh) at this host's scale
 case $1 in
  baseline) echo "http://localhost:8080 --raw $R/get.raw,$R/post_cl.raw,$R/post_chunked.raw -c $C_BASE -t $CLIENT_N -d 10s -p 1" ;;
  json|jsonwarm) echo "http://localhost:8080 --raw-dir $R/json --seed 2026 -c $C_BASE -t $CLIENT_N -d 15s -p 1 -r 25" ;;
  a*) echo "http://localhost:8080 --raw $R/async-delay.raw -c ${1#a} -t $CLIENT_N -d 10s -p 1" ;;
 esac
}
gc() { # gc <profile>: gcannon on the generator CPUs; json runs under the arena's checker
 local p=$1
 local check=()
 [[ $p == json* ]] && check=(taskset -c "$CLIENT" python3 "$S/json_checker.py" --corpus "$R/json" --port 8080 --)
 # shellcheck disable=SC2046
 timeout 60 "${check[@]}" taskset -c "$CLIENT" gcannon $(gc_args "$p") 2>&1 || true
}
threads() { # threads <pid>: each server thread's name and voluntary/involuntary context switches
 local t
 for t in /proc/"$1"/task/*; do
  printf '%s %s %s %s\n' "${t##*/}" "$(cat "$t/comm" 2>/dev/null)" "$(awk '/^voluntary_ctxt_switches/{print $2}' "$t/status" 2>/dev/null)" "$(awk '/^nonvoluntary_ctxt_switches/{print $2}' "$t/status" 2>/dev/null)"
 done
}
snap() { # snap <file prefix> <0|1> <cgroup> <pid>: the counters read before and after a run
 threads "$4" > "$1.thr$2"; cat /proc/stat > "$1.stat$2"; cat "$3/cpu.stat" > "$1.cpu$2"
 cat /proc/interrupts > "$1.irq$2"; cat /proc/softirqs > "$1.sirq$2"; date +%s.%N > "$1.t$2"
}
run() { # run <arm> <profile> <label> [dir]: one run in the arm's running container
 local arm=$1 p=$2 label=$3 dir=${4:-out/runs} cg pid; cg=$(cg_of "$arm"); pid=$(docker inspect -f '{{.State.Pid}}' "st-$arm")
 local f=$dir/$label
 if [[ $p == json ]]; then gc jsonwarm > "$f.warm"; sleep 2; fi
 snap "$f" 0 "$cg" "$pid"
 gc "$p" > "$f.gc"
 snap "$f" 1 "$cg" "$pid"
 printf '%s %s %s %s\n' "$label" "$arm" "$p" "$(grep -oP '2xx=\K\d+' "$f.gc" | head -1)"
}
left() { echo $(( UP_DEADLINE - $(date +%s) )); }

# ── 1. Validation: validate.sh with baseline, limited-conn, async and json, as the arena runs it ──
cd arena
for arm in "${ARMS[@]}"; do
 if grep -qE '=== Results: [0-9]+ passed, 0 failed' "../out/validation-$arm.log" 2>/dev/null; then echo "validation $arm: kept from the first pass"; continue; fi
 fw=tp$arm; mkdir -p "frameworks/$fw"
 printf '{"display_name":"%s","language":"Rust","type":"experimental","engine":"%s","tests":["baseline","limited-conn","async","json"],"spec":[]}\n' "$fw" "$fw" > "frameworks/$fw/meta.json"
 printf '#!/bin/sh\nset -eu\ndocker tag %s:%s httparena-%s\n' "$TAG" "$arm" "$fw" > "frameworks/$fw/build.sh"; chmod +x "frameworks/$fw/build.sh"
 bash scripts/validate.sh "$fw" > "../out/validation-$arm.log" 2>&1 || echo "validation $arm returned nonzero"
 grep -E '=== Results' "../out/validation-$arm.log" || true
 docker rm -f -v "httparena-validate-$fw" > /dev/null 2>&1 || true
done
cd ..
# ── 2. Answers: the same bytes from every arm, date line dropped; one /delay/10's time ──
for arm in "${ARMS[@]}"; do
 start_arm "$arm" || continue
 {
  curl -s -i "http://127.0.0.1:8080/baseline11?a=13&b=42"; echo; echo ---
  curl -s -i -X POST -H 'Content-Type: text/plain' -d 20 "http://127.0.0.1:8080/baseline11?a=13&b=42"; echo; echo ---
  curl -s -i "http://127.0.0.1:8080/delay/10"; echo
 } | grep -vi '^date:' > "out/answers/$arm.txt"
 for i in 1 2 3 4 5; do curl -s -o /dev/null -w '%{time_total}\n' "http://127.0.0.1:8080/delay/10"; done > "out/answers/$arm-delay-times.txt"
 threads "$(docker inspect -f '{{.State.Pid}}' "st-$arm")" > "out/answers/$arm-threads.txt"
 stop_arm "$arm"
done
for arm in "${ARMS[@]:1}"; do diff -u out/answers/m.txt "out/answers/$arm.txt" > "out/answers/m-vs-$arm.diff" && echo "answers $arm: identical to m" || echo "answers $arm: differ from m (see diff)"; done

# ── 2b. Counter pass: the counter arms in xarms.txt, each run read from /diag (not in the rounds) ──
if [ -f xarms.txt ]; then
 read -r -a XARMS < <(tr -d '\r' < xarms.txt)
 mkdir -p out/diag
 for arm in "${XARMS[@]}"; do
  for p in a500 a2000 a4000 a8000 a16000; do
   [ -s "out/diag/d1-$arm-$p.json" ] && continue
   start_arm "$arm" || continue
   run "$arm" "$p" "d1-$arm-$p" out/diag
   curl -s -m 10 "http://127.0.0.1:8080/diag" > "out/diag/d1-$arm-$p.json" || echo "diag read failed d1-$arm-$p"
   stop_arm "$arm"
   sleep 2
  done
 done
 echo "counter pass done $(date -uIs)"
fi

# ── 2c. Hardware counters only (no tracepoints, so the load is the rounds'): cycles, instructions
# and cache, TLB and branch misses in the server's cgroup over 6 s of a 12 s run ──
hw_pass() { # hw_pass <n>
 local n=$1 arm p cg rel f ev g e gp
 command -v perf > /dev/null || return 0
 mkdir -p out/hw
 for p in a4000 a2000; do
  for arm in "${ARMS[@]}"; do
   f=out/hw/h$n-$arm-$p
   [ -s "$f.stat" ] && continue
   start_arm "$arm" || continue
   cg=$(cg_of "$arm"); rel=${cg#/sys/fs/cgroup/}; ev=""; g=""
   for e in cycles:u cycles:k instructions:u instructions:k L1-dcache-load-misses L1-icache-load-misses LLC-load-misses LLC-loads dTLB-load-misses iTLB-load-misses branch-misses syscalls:sys_enter_sendto; do ev="$ev,$e"; g="$g,$rel"; done
   cat "$cg/cpu.stat" > "$f.cpu0"
   timeout 60 taskset -c "$CLIENT" gcannon $(gc_args "$p" | sed 's/-d 10s/-d 12s/') > "$f.gc" 2>&1 &
   gp=$!
   sleep 3.5
   cat "$cg/cpu.stat" > "$f.wcpu0"; date +%s.%N > "$f.wt0"
   taskset -c "$CLIENT" perf stat -a -x, -e "${ev#,}" -G "${g#,}" -o "$f.stat" -- sleep 6 > "$f.perf.log" 2>&1 || echo "$f perf stat exit $?"
   cat "$cg/cpu.stat" > "$f.wcpu1"; date +%s.%N > "$f.wt1"
   wait "$gp" || true
   cat "$cg/cpu.stat" > "$f.cpu1"
   printf '%s %s\n' "$f" "$(grep -oP '2xx=\K\d+' "$f.gc" | head -1)"
   stop_arm "$arm"; sleep 2
  done
 done
}
hw_pass 1
echo "hw pass 1 done $(date -uIs)"

# ── 3. Alternating rounds: the arm order rotates each round and reverses on even rounds ──
PROFILES=(baseline json a500 a2000 a4000 a8000 a16000)
N=${#ARMS[@]}
ROUND_S=$(( N * 120 + 30 ))   # a round of four arms took about 470 s on scale-timer's screens
for r in $(seq 1 "$ROUNDS"); do
 if (( $(left) < ROUND_S )); then echo "skip round $r: $(left)s left"; continue; fi
 order=()
 for i in $(seq 0 $(( N - 1 ))); do order+=("${ARMS[$(( (i + r - 1) % N ))]}"); done
 if (( r % 2 == 0 )); then rev=(); for (( i = N - 1; i >= 0; i-- )); do rev+=("${order[$i]}"); done; order=("${rev[@]}"); fi
 for arm in "${order[@]}"; do
  if (( $(left) < 60 )); then echo "skip r$r-$arm: $(left)s left"; continue; fi
  for p in "${PROFILES[@]}"; do
   start_arm "$arm" || continue
   run "$arm" "$p" "r$r-$arm-$p"
   stop_arm "$arm"
   sleep 2
  done
 done
 echo "round $r done $(date -uIs)"
done
date -uIs > out/rounds-complete
if (( $(left) > 200 )); then hw_pass 2; fi
python3 /root/up/summarize.py out > out/summary.txt 2>&1 || echo "summarize failed"
date -uIs > out/complete
