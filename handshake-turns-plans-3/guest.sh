#!/usr/bin/env bash
# handshake-turns guest (one fresh c-8). Arms: m (the base commit), n (the base's image again, the
# A/A's second side), s (the head) and, in C only and with no gate, y (the head with nothing owed:
# OWED_AT_MOST set to 0, so rules 1 to 3 alone). The images are built here from the staged sources.
# A: the synchronized TLS burst (192 established HTTPS clients on one client CPU, newcomer
#    processes on the other three; bursts of 1,024, 2,048 and 4,096) on the default runtime and
#    per_core, a fresh server container each trial, and a lone-newcomer run (TLS connections one
#    at a time, nothing else on the server).
# C: the 1,024 burst while plain HTTP load from gcannon (256 connections, pipeline 4, two client
#    CPUs) keeps the server's CPUs busy, newcomers from one process on a third.
# Round r of A and of C uses seed r of the plan's list for every arm, runtime and burst; the arms'
# order rotates each round. No trial is run twice. Before round 1, a preflight runs one trial of
# each kind into out/preflight, which no reading uses.
set -euo pipefail
cd /root/up
export LC_ALL=C TZ=UTC DEBIAN_FRONTEND=noninteractive
: "${UP_DEADLINE:?}"
SEEDS=(425 431 433 439 443 449 457 461 463 467 479 487)
ROUNDS_A=12; ROUNDS_C=8
mkdir -p out/trials out/lone out/sat out/build
exec > >(tee -a out/guest.log) 2>&1
trap 'echo "guest exit $? $(date -uIs)"' EXIT
L=(--label agent.owner=claude --label agent.task=handshake-turns)
if [ ! -f out/setup-done ]; then
cloud-init status --wait || test $? = 2
apt-get -q update > out/apt.log 2>&1
apt-get -qy install docker.io nftables python3 curl iproute2 >> out/apt.log 2>&1
nft add table inet arena
nft 'add chain inet arena guard { type filter hook prerouting priority -310; policy accept; }'
nft 'add rule inet arena guard iifname != "lo" tcp dport { 8080, 8081 } drop'
nft list table inet arena > out/firewall.txt
systemctl start docker
uname -a > out/kernel.txt; lscpu > out/lscpu.txt; lscpu -e > out/cpus.txt; python3 -V > out/python.txt
sha256sum -c staged.sha256
cp staged.sha256 out/
mkdir -p fixture; tar -xf fixture.tar -C fixture
tar -xf harness.tar
for side in base head alone; do
 rm -rf "ctx-$side"; mkdir -p "ctx-$side/corten" "ctx-$side/app/src" "ctx-$side/out"
 if [ "$side" = alone ]; then
  tar -xf corten-head.tar -C "ctx-$side/corten"
  sed -i 's|^pub(crate) const OWED_AT_MOST: u64 = 10_000_000;|pub(crate) const OWED_AT_MOST: u64 = 0;|' "ctx-$side/corten/crates/corten/src/turns.rs"
  grep -q '^pub(crate) const OWED_AT_MOST: u64 = 0;' "ctx-$side/corten/crates/corten/src/turns.rs"
 else
  tar -xf "corten-$side.tar" -C "ctx-$side/corten"
 fi
 cp entry/Cargo.toml entry/Cargo.lock "ctx-$side/app/"; cp entry/src/main.rs "ctx-$side/app/src/"
 sed -i 's#path = "/corten/crates/corten"#path = "../corten/crates/corten"#' "ctx-$side/app/Cargo.toml"
 grep -q 'path = "../corten/crates/corten"' "ctx-$side/app/Cargo.toml"
 start=$(date +%s)
 docker run --rm --network host "${L[@]}" -v "/root/up/ctx-$side":/ctx -e CARGO_TARGET_DIR=/target rust:1-trixie bash -euo pipefail -c '
  rustc -V; cargo -V
  cd /ctx/app && cargo build --release --locked
  cp /target/release/httparena-corten /ctx/out/server && cp /ctx/app/Cargo.lock /ctx/out/server.lock' > "out/build/$side.log" 2>&1 || { echo "build $side failed"; tail -30 "out/build/$side.log"; exit 1; }
 cmp "ctx-$side/out/server.lock" entry/Cargo.lock
 cat > "ctx-$side/out/Dockerfile" <<'EOF'
FROM debian:trixie-slim
RUN apt-get -o Acquire::ForceIPv4=true update && apt-get -o Acquire::ForceIPv4=true install -y --no-install-recommends libjemalloc2 && rm -rf /var/lib/apt/lists/*
ENV LD_PRELOAD=libjemalloc.so.2
ENV MALLOC_CONF=background_thread:true,tcache_max:524288
COPY server /server
COPY server.lock /server.lock
ENV HOST=0.0.0.0
CMD ["/server"]
EOF
 docker build --network host "${L[@]}" -t "handshake-turns:$side" "ctx-$side/out" >> "out/build/$side.log" 2>&1
 echo "built handshake-turns:$side in $(( $(date +%s) - start ))s: server $(sha256sum "ctx-$side/out/server" | cut -d' ' -f1)"
done
docker build --network host "${L[@]}" --build-arg GCANNON_REF=8fb4eedc362a5091c2d6f2142ae9e3b555914834 \
 -t handshake-turns:gcannon gcannon > out/build/gcannon.log 2>&1 || { echo "gcannon failed"; tail -30 out/build/gcannon.log; exit 1; }
docker image inspect --format '{{.RepoTags}} {{.Id}}' handshake-turns:base handshake-turns:head handshake-turns:alone handshake-turns:gcannon rust:1-trixie debian:trixie-slim > out/images.txt
sha256sum ctx-base/out/server ctx-head/out/server ctx-alone/out/server > out/servers.sha256
id=$(docker create "${L[@]}" handshake-turns:gcannon)
docker cp "$id:/usr/local/bin/gcannon" /usr/local/bin/gcannon
docker cp "$id:/usr/lib/liburing.so.2.9" /usr/local/lib/liburing.so.2.9
docker rm -v "$id"
ln -sf liburing.so.2.9 /usr/local/lib/liburing.so.2
ldconfig
gcannon --version > out/gcannon-version.txt 2>&1 || true
printf 'GET /json/50?m=2 HTTP/1.1\r\nHost: localhost:8080\r\n\r\n' > /root/up/json-plain.raw
touch out/setup-done
echo "setup done $(date -uIs)"
fi
for g in /sys/devices/system/cpu/cpu*/cpufreq/scaling_governor; do [ -w "$g" ] && echo performance > "$g" || true; done
sysctl -w net.core.somaxconn=65535 net.ipv4.tcp_max_syn_backlog=65535 net.core.netdev_max_backlog=65535 \
 net.ipv4.ip_local_port_range='1024 65535' net.ipv4.tcp_max_tw_buckets=131072 net.ipv4.tcp_tw_reuse=1 \
 net.ipv4.ip_local_reserved_ports='8080,8081' net.core.rmem_max=7500000 net.core.wmem_max=7500000 > out/sysctl.txt
sysctl net.ipv4.tcp_syncookies net.ipv4.tcp_abort_on_overflow net.ipv4.tcp_syn_retries net.ipv4.tcp_synack_retries net.ipv4.tcp_rmem >> out/sysctl.txt
ip link set lo mtu 1500
ulimit -n 1048576
python3 - <<'PY'
from pathlib import Path
import os
cores = sorted(os.sched_getaffinity(0))
groups = sorted({tuple(sorted(int(x) for part in Path(f'/sys/devices/system/cpu/cpu{c}/topology/thread_siblings_list').read_text().strip().split(',') for x in (range(int(part.split('-')[0]), int(part.split('-')[-1]) + 1)))) for c in cores})
server = sorted(n for g in groups[:len(groups) // 2] for n in g)
client = sorted(set(cores) - set(server))
assert len(server) == 4 and len(client) == 4, (server, client)
Path('out/placement.env').write_text(f"SERVER={','.join(map(str, server))}\nMAIN={client[0]}\nNEWCOMERS={','.join(map(str, client[1:]))}\nONE={client[1]}\nLOAD={','.join(map(str, client[2:]))}\nLOAD_N={len(client[2:])}\n")
PY
source out/placement.env; cat out/placement.env
OUT=out
left() { echo $(( UP_DEADLINE - $(date +%s) )); }
image() { case $1 in m|n) echo handshake-turns:base ;; s) echo handshake-turns:head ;; y) echo handshake-turns:alone ;; esac; }
start() { # start <arm> <mode default|per>: a fresh server container on the server CPUs, with the arena's docker flags
 local arm=$1 mode=$2 env=()
 [ "$mode" = per ] && env+=(-e PER_CORE=1)
 docker rm -f -v ht > /dev/null 2>&1 || true
 ID=$(docker run -d --name ht "${L[@]}" --network host --security-opt seccomp=unconfined --ulimit memlock=-1:-1 \
  --ulimit nofile=1048576:1048576 --cpuset-cpus "$SERVER" "${env[@]}" \
  -v /root/up/fixture/dataset.json:/data/dataset.json:ro -v /root/up/fixture/certs:/certs:ro "$(image "$arm")")
 CG=/sys/fs/cgroup/system.slice/docker-$ID.scope
 for i in $(seq 1 100); do curl -ksf -m 1 -o /dev/null "https://127.0.0.1:8081/json/1?m=1" && return 0; sleep 0.1; done
 echo "ht $arm $mode did not answer"; docker logs --tail 20 ht; return 1
}
stop() { docker rm -f -v ht > /dev/null 2>&1 || true; }
threads() { ps -T -p "$(docker inspect -f '{{.State.Pid}}' ht)" -o comm= | sort | uniq -c > "$1"; }
trial() { # trial <round> <arm> <mode> <burst>
 local r=$1 arm=$2 mode=$3 n=$4 d="$OUT/trials/r$1-$2-$3-$4"
 mkdir -p "$d"
 start "$arm" "$mode" || return 1
 curl -ksf -m 1 "https://127.0.0.1:8081/json/10?m=2" > "$d/answer.json" || { echo "$d: no answer"; stop; return 1; }
 ss -ltnH > "$d/listen.txt"; threads "$d/threads.txt"
 cat "$CG/cpu.stat" > "$d/cpu0"
 timeout 90 python3 -I burst.py "$d" "$n" "$MAIN" "$NEWCOMERS" "${SEEDS[$(( r - 1 ))]}" > "$d/burst.log" 2>&1 && touch "$d/ok" || echo "$d: burst failed $(tail -1 "$d/burst.log")"
 cat "$CG/cpu.stat" > "$d/cpu1"; cat "$CG/memory.peak" > "$d/memory.peak" 2>/dev/null || true
 stop
}
lone() { # lone <round> <arm> <mode>: TLS connections one at a time on an idle server
 local f="$OUT/lone/r$1-$2-$3"
 start "$2" "$3" || return 1
 cat "$CG/cpu.stat" > "$f.cpu0"
 timeout 60 taskset -c "$MAIN" python3 -I lone.py 400 > "$f.json" 2> "$f.err" || echo "$f: lone failed"
 cat "$CG/cpu.stat" > "$f.cpu1"
 stop
}
sat() { # sat <round> <arm> <mode>: the 1,024 burst on a server kept busy by plain HTTP load
 local d="$OUT/sat/r$1-$2-$3" gc
 mkdir -p "$d"
 start "$2" "$3" || return 1
 threads "$d/threads.txt"
 taskset -c "$LOAD" gcannon http://localhost:8080 --raw /root/up/json-plain.raw -c 256 -t "$LOAD_N" -d 14s -p 4 > "$d/gc" 2>&1 &
 gc=$!
 sleep 1.5
 cat "$CG/cpu.stat" > "$d/cpu0"; date +%s.%N > "$d/t0"
 timeout 90 python3 -I burst.py "$d" 1024 "$MAIN" "$ONE" "${SEEDS[$(( $1 - 1 ))]}" > "$d/burst.log" 2>&1 && touch "$d/ok" || echo "$d: burst failed $(tail -1 "$d/burst.log")"
 cat "$CG/cpu.stat" > "$d/cpu1"; date +%s.%N > "$d/t1"
 kill -0 "$gc" 2>/dev/null && touch "$d/load-outlasted"
 wait "$gc" || true
 cat "$CG/memory.peak" > "$d/memory.peak" 2>/dev/null || true
 stop
}
rotate() { # rotate <round> <arms...>: the arms, starting one further along each round
 local r=$1; shift; local a=("$@") n=$# i
 for i in $(seq 0 $(( n - 1 ))); do printf '%s ' "${a[$(( (i + r - 1) % n ))]}"; done
}
# Answers: base and head answer alike on both ports.
if [ ! -f out/answers-done ]; then
 for arm in m s; do
  start "$arm" default || continue
  { curl -s -i "http://127.0.0.1:8080/baseline11?a=13&b=42"; echo; curl -s -i -X POST -d 20 "http://127.0.0.1:8080/baseline11?a=13&b=42"; echo
    curl -s -i "http://127.0.0.1:8080/delay/10"; echo; curl -ks -i "https://127.0.0.1:8081/json/3?m=2"; echo; } | grep -vi '^date:' > "out/answers-$arm.txt"
  stop
 done
 diff -u out/answers-m.txt out/answers-s.txt > out/answers-m-vs-s.diff && echo "answers s: identical to m" || echo "answers s: differ"
 touch out/answers-done
fi
# Preflight: one trial of each kind into out/preflight, which no reading uses. It proves the
# harness end to end before round 1; the run stops here if one did not give what the summary reads.
if [ ! -f out/preflight-done ]; then
 OUT=out/preflight; mkdir -p "$OUT/trials" "$OUT/lone" "$OUT/sat"
 trial 1 s per 1024; lone 1 m default; sat 1 y default
 OUT=out
 python3 -I summarize.py out/preflight > out/preflight.txt 2>&1 || { echo "preflight: the summary could not read it"; tail -5 out/preflight.txt; exit 1; }
 mv out/summary.json out/preflight.json
 python3 -I - <<'PY' || { echo "preflight failed"; exit 1; }
import json
j = json.load(open('out/preflight.json'))
assert j['bad'] == [], j['bad']
assert [len(j[k]) for k in ('burst_rows', 'lone_rows', 'sat_rows')] == [1, 1, 1], [len(j[k]) for k in ('burst_rows', 'lone_rows', 'sat_rows')]
s = j['sat_rows'][0]
assert s['outlasted'] and s['load_rps'] and s['errors'] == 0 and j['burst_rows'][0]['errors'] == 0, s
PY
 touch out/preflight-done; echo "preflight done $(date -uIs)"
fi
for r in $(seq 1 "$ROUNDS_A"); do
 for mode in default per; do
  for n in 1024 4096 2048; do
   for arm in $(rotate "$r" m n s); do
    if (( $(left) < 120 )); then echo "skip A r$r: $(left)s left"; continue; fi
    trial "$r" "$arm" "$mode" "$n" || true
    sleep 1
   done
  done
  for arm in $(rotate "$r" m n s); do
   if (( $(left) < 120 )); then continue; fi
   lone "$r" "$arm" "$mode" || true
  done
 done
 echo "round A$r done $(date -uIs)"
 if (( r <= ROUNDS_C )); then
  for mode in default per; do
   for arm in $(rotate "$r" m n s y); do
    if (( $(left) < 120 )); then echo "skip C r$r: $(left)s left"; continue; fi
    sat "$r" "$arm" "$mode" || true
    sleep 1
   done
  done
  echo "round C$r done $(date -uIs)"
 fi
done
date -uIs > out/complete
