#!/usr/bin/env bash
# fd-pregrow confidence run guest (one c-8 droplet), as declared in the pull request. Arms: a (main
# 7d599f84ca), b (the head 24c2e6581f: table grown to 65,536 on a blocking thread), c (the head with
# the cap at 8,192, a research build) and d (a's image and binary, started by a bash wrapper that first
# grows the table to 65,536, a descriptor at 65,535 opened and closed, then execs it).
# No TLS burst steps in this run.
# B: plain HTTP with gcannon (the arena's baseline at its density, async at 1x and 2x) on per_core
#    (the arena's runtime) and the default runtime, a fresh container each run, arms a b c d; then
#    async 2x with the connects staggered (gcannon --ramp-up 2s: one connection a client thread opens
#    in the warmup, the rest evenly over the window's first 2 s), arms a b. Arms rotate each round.
# D: after the rounds, mechanism diagnostics on a and b at async 2x per_core: a latency time series
#    in 10 ms bins (a gcannon build whose only change is the timeline's interval, one idle connection
#    a client thread, which gcannon needs for its timeline) and each worker's
#    accepted connections and their accept times in 10 ms bins (bpftrace).
set -euo pipefail
cd /root/up
export LC_ALL=C TZ=UTC DEBIAN_FRONTEND=noninteractive
: "${UP_DEADLINE:?}"
ROUNDS=${ROUNDS:-12}
mkdir -p out/trials out/runs
exec > >(tee -a out/guest.log) 2>&1
trap 'echo "guest exit $? $(date -uIs)"' EXIT
L=(--label agent.owner=claude --label agent.task=fd-pregrow)
if [ ! -f out/setup-done ]; then
cloud-init status --wait || test $? = 2
apt-get -q update > out/apt.log 2>&1
apt-get -qy install docker.io nftables python3 curl iproute2 bpftrace >> out/apt.log 2>&1
nft add table inet arena
nft 'add chain inet arena guard { type filter hook prerouting priority -310; policy accept; }'
nft 'add rule inet arena guard iifname != "lo" tcp dport { 8080, 8081 } drop'
nft list table inet arena > out/firewall.txt
systemctl start docker
uname -a > out/kernel.txt; lscpu > out/lscpu.txt; lscpu -e > out/cpus.txt; python3 -V > out/python.txt
sha256sum -c staged.sha256
docker load -i images.tar.gz
docker image inspect --format '{{.RepoTags}} {{.Id}}' fd-pregrow:m fd-pregrow:h fd-pregrow:c fd-pregrow:gcannon fd-pregrow:gcannon-diag > out/images.txt
id=$(docker create "${L[@]}" fd-pregrow:gcannon)
docker cp "$id:/usr/local/bin/gcannon" /usr/local/bin/gcannon
docker rm -v "$id"
id=$(docker create "${L[@]}" fd-pregrow:gcannon-diag)
docker cp "$id:/usr/local/bin/gcannon" /usr/local/bin/gcannon-diag
docker cp "$id:/usr/lib/liburing.so.2.9" /usr/local/lib/liburing.so.2.9
docker rm -v "$id"
ln -sf liburing.so.2.9 /usr/local/lib/liburing.so.2
ldconfig
gcannon --version > out/gcannon-version.txt 2>&1 || true
mkdir -p fixture; tar -xf fixture.tar -C fixture
touch out/setup-done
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
Path('out/placement.env').write_text(f"SERVER={','.join(map(str, server))}\nMAIN={client[0]}\nNEWCOMERS={','.join(map(str, client[1:]))}\nCLIENT={','.join(map(str, client))}\nCLIENT_N={len(client)}\nSERVER_N={len(server)}\n")
PY
source out/placement.env; cat out/placement.env
R=/root/up/fixture/requests
C_BASE=$(( 64 * SERVER_N )); C_ASYNC=$(( 500 * SERVER_N ))
echo "connections: baseline $C_BASE, async $C_ASYNC (x1 x2)" | tee out/connections.txt
left() { echo $(( UP_DEADLINE - $(date +%s) )); }
start() { # start <arm> <mode default|per>: a fresh server container on the server CPUs, with the arena's docker flags
 local arm=$1 mode=$2 env=() img= cmd=()
 case $arm in a|d) img=fd-pregrow:m ;; b) img=fd-pregrow:h ;; c) img=fd-pregrow:c ;; esac
 [ "$mode" = per ] && env+=(-e PER_CORE=1)
 [ "$arm" = d ] && cmd=(bash -c 'exec 65535</dev/null; exec 65535<&-; exec /server')
 docker rm -f -v fp > /dev/null 2>&1 || true
 ID=$(docker run -d --name fp "${L[@]}" --network host --security-opt seccomp=unconfined --ulimit memlock=-1:-1 \
  --ulimit nofile=1048576:1048576 --cpuset-cpus "$SERVER" "${env[@]}" \
  -v /root/up/fixture/dataset.json:/data/dataset.json:ro -v /root/up/fixture/certs:/certs:ro "$img" "${cmd[@]}")
 CG=/sys/fs/cgroup/system.slice/docker-$ID.scope; PID=$(docker inspect -f '{{.State.Pid}}' fp)
 for i in $(seq 1 100); do curl -ksf -m 1 -o /dev/null "https://127.0.0.1:8081/json/1?m=1" && return 0; sleep 0.1; done
 echo "fp $arm $mode did not answer"; docker logs --tail 20 fp; return 1
}
stop() { docker rm -f -v fp > /dev/null 2>&1 || true; }
fdsize() { awk '/^FDSize/{print $2}' "/proc/$PID/status" > "$1" 2>/dev/null || true; ls "/proc/$PID/fd" | sort -n | tr '\n' ' ' > "$1.open" 2>/dev/null || true; tr '\0' ' ' < "/proc/$PID/cmdline" > "$1.cmdline" 2>/dev/null || true; }
idle() { # idle <prefix>: the container's memory before the load
 cat "$CG/memory.current" > "$1.current" 2>/dev/null || true
 awk '$1=="kernel"||$1=="slab_unreclaimable"||$1=="anon"{print}' "$CG/memory.stat" > "$1.memstat" 2>/dev/null || true
}
threads() { ps -T -p "$PID" -o comm= | sort | uniq -c > "$1"; }
trial() { # trial <round> <arm> <mode> <burst>
 local r=$1 arm=$2 mode=$3 n=$4 d="out/trials/r$1-$2-$3-$4"
 mkdir -p "$d"
 start "$arm" "$mode" || return 1
 curl -ksf -m 1 "https://127.0.0.1:8081/json/10?m=2" > "$d/answer.json" || { echo "$d: no answer"; stop; return 1; }
 ss -ltnH > "$d/listen.txt"; threads "$d/threads.txt"; fdsize "$d/fdsize.txt"; idle "$d/idle"
 cat "$CG/cpu.stat" > "$d/cpu0"
 timeout 90 python3 -I burst.py "$d" "$n" "$MAIN" "$NEWCOMERS" > "$d/burst.log" 2>&1 && touch "$d/ok" || echo "$d: burst failed $(tail -1 "$d/burst.log")"
 fdsize "$d/fdsize-after.txt"
 cat "$CG/cpu.stat" > "$d/cpu1"; cat "$CG/memory.peak" > "$d/memory.peak" 2>/dev/null || true
 stop
 printf '%s fd %s->%s %s\n' "$d" "$(cat "$d/fdsize.txt")" "$(cat "$d/fdsize-after.txt")" "$(python3 -c 'import sys,json;from pathlib import Path;l=Path(sys.argv[1]).read_text().splitlines();i=[j for j,x in enumerate(l) if x.startswith("TcpExt:")][0];a=dict(zip(l[i].split()[1:],l[i+1].split()[1:]));print(a["ListenOverflows"],a["TCPSynRetrans"])' "$d/net-after" 2>/dev/null)"
}
args() { # args <profile> <step>: the arena's gcannon arguments at this host's scale, x<step> connections
 case $1 in
  baseline) echo "http://localhost:8080 --raw $R/get.raw,$R/post_cl.raw,$R/post_chunked.raw -c $(( $2 * C_BASE )) -t $CLIENT_N -d 10s -p 1" ;;
  async) echo "http://localhost:8080 --raw $R/async-delay.raw -c $(( $2 * C_ASYNC )) -t $CLIENT_N -d 10s -p 1" ;;
  stagger) echo "http://localhost:8080 --raw $R/async-delay.raw -c $(( $2 * C_ASYNC )) -t $CLIENT_N -d 10s -p 1 --ramp $CLIENT_N --ramp-up 2s" ;;
 esac
}
measure() { # measure <round> <arm> <mode> <profile> <step>: one gcannon run against a fresh container
 local f="out/runs/r$1-$2-$3-$4-x$5"
 start "$2" "$3" || return 1
 args "$4" "$5" > "$f.args"; ss -ltnH > "$f.ss" 2>&1 || true; threads "$f.threads"; fdsize "$f.fdsize"; idle "$f.idle"
 nstat -n > /dev/null 2>&1 || true
 cat "$CG/cpu.stat" > "$f.cpu0"; date +%s.%N > "$f.t0"
 # shellcheck disable=SC2046
 timeout 120 taskset -c "$CLIENT" gcannon $(args "$4" "$5") > "$f.gc" 2>&1 || true
 date +%s.%N > "$f.t1"; cat "$CG/cpu.stat" > "$f.cpu1"; fdsize "$f.fdsize-after"
 nstat 2>/dev/null > "$f.nstat" || true
 cat "$CG/memory.peak" > "$f.peak" 2>/dev/null || true
 stop
 printf '%s %s %s\n' "$f" "$(grep -oP '2xx=\K\d+' "$f.gc" | head -1)" "$(awk '$1=="TcpExtListenOverflows"{print $2}' "$f.nstat")"
}
rotate() { # rotate <round> <arms...>: the arms, starting one further along each round
 local r=$1; shift; local a=("$@") n=$# i
 for i in $(seq 0 $(( n - 1 ))); do printf '%s ' "${a[$(( (i + r - 1) % n ))]}"; done
}
# Answers: the four arms answer alike on both ports.
if [ ! -f out/answers-done ]; then
 for arm in a b c d; do
  start "$arm" default || continue
  { curl -s -i "http://127.0.0.1:8080/baseline11?a=13&b=42"; echo; curl -s -i -X POST -d 20 "http://127.0.0.1:8080/baseline11?a=13&b=42"; echo
    curl -s -i "http://127.0.0.1:8080/delay/10"; echo; curl -ks -i "https://127.0.0.1:8081/json/3?m=2"; echo; } | grep -vi '^date:' > "out/answers-$arm.txt"
  fdsize "out/answers-$arm.fdsize"
  stop
 done
 for arm in b c d; do diff -u out/answers-a.txt "out/answers-$arm.txt" > "out/answers-a-vs-$arm.diff" && echo "answers $arm: identical to a" || echo "answers $arm: differ"; done
 touch out/answers-done
fi
STEPS=(baseline:1 async:1 async:2)
for r in $(seq 1 "$ROUNDS"); do
 if (( $(left) < 600 )); then echo "skip round $r: $(left)s left"; break; fi
 for mode in per default; do
  for spec in "${STEPS[@]}"; do
   for arm in $(rotate "$r" a b c d); do
    if (( $(left) < 300 )); then echo "skip B r$r: $(left)s left"; continue; fi
    measure "$r" "$arm" "$mode" "${spec%%:*}" "${spec##*:}" || true
    sleep 1
   done
  done
  for arm in $(rotate "$r" a b); do
   if (( $(left) < 300 )); then echo "skip S r$r: $(left)s left"; continue; fi
   measure "$r" "$arm" "$mode" stagger 2 || true
   sleep 1
  done
 done
 echo "round B$r done $(date -uIs)"
done
date -uIs > out/complete
# D: mechanism diagnostics, a and b at async 2x per_core, twice each, after the rounds.
diag() { # diag <n> <arm>
 local f="out/diag/d$1-$2"
 mkdir -p out/diag
 start "$2" per || return 1
 fdsize "$f.fdsize"
 bpftrace -e 'tracepoint:syscalls:sys_exit_accept4 /pid == $1 && args.ret >= 0/ { if (@t0 == 0) { @t0 = nsecs; } @accepted[comm] = count(); @at[comm, (nsecs - @t0) / 10000000] = count(); }' "$PID" > "$f.bt" 2> "$f.bt.err" &
 local bt=$!
 for i in $(seq 1 100); do grep -q Attaching "$f.bt" 2>/dev/null && break; sleep 0.1; done
 sleep 1
 # shellcheck disable=SC2046
 GCANNON_TIMELINE_MS=10 timeout 120 taskset -c "$CLIENT" gcannon-diag $(args async 2) --idle "$CLIENT_N" > "$f.timeline" 2> "$f.err" || true
 kill -INT "$bt"; wait "$bt" || true
 stop
 echo "$f $(grep -c . "$f.timeline") timeline lines, $(grep -c '@accepted' "$f.bt") workers"
}
for n in 1 2; do for arm in a b; do if (( $(left) > 120 )); then diag "$n" "$arm" || true; fi; done; done
date -uIs > out/diag-complete