#!/usr/bin/env bash
# mem.sh <label> <server binary> <tls|plain>: one held-connection memory run. The server (the
# entry app) runs in a transient systemd scope of its own with jemalloc preloaded, on half the
# host's hardware threads; the hold client runs on the other half, grows a fleet of keep-alive
# connections to each step, holds each step 10 seconds, and reads the scope's cgroup v2
# memory.current at each. Env: CERTS (server.crt, server.key), HOLD (the hold client), OUT,
# SERVER_CPUS, CLIENT_CPUS, JEMALLOC (the library to preload).
set -euo pipefail
label=$1 server=$2 mode=$3
out=$OUT/$label
mkdir -p "$out"
unit=heldmem-$label-$$
systemd-run --user --scope --quiet --unit "$unit" -p MemoryMax=24G \
  taskset -c "$SERVER_CPUS" env LD_PRELOAD="$JEMALLOC" MALLOC_CONF=background_thread:true,tcache_max:524288 \
  HOST=0.0.0.0 PORT=8080 CERTS="$CERTS" "$server" > "$out/server.log" 2>&1 &
cg=/sys/fs/cgroup/user.slice/user-$(id -u).slice/user@$(id -u).service/app.slice/$unit.scope
for i in $(seq 1 100); do
  if ss -ltn | grep -q ':8081 '; then break; fi
  sleep 0.1
done
port=8080; tlsflag=
if [[ $mode == tls ]]; then port=8081; tlsflag=--tls; fi
taskset -c "$CLIENT_CPUS" "$HOLD" --port $port $tlsflag --addrs 16 --steps 1024,20000,50000,100000 --hold 10 \
  --threads 16 --connect-limit 512 --cgroup "$cg" > "$out/steps.jsonl"
kill $(cat "$cg/cgroup.procs" 2>/dev/null) 2>/dev/null || true
for i in $(seq 1 50); do [[ -e $cg ]] || break; sleep 0.2; done
sleep 2
echo "== $label"
cat "$out/steps.jsonl"
