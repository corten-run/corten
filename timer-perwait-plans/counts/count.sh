#!/usr/bin/env bash
# Mini PC: count one arm's user instructions a request under the arena's async load, and take a
# flat profile of where they go. The server runs from the arm's image as this user (so perf may
# read it), on 4 CPUs; gcannon on 4 others. Usage: count.sh <arm> <connections> [profile]
# Prints: arm conns 2xx instructions:u cycles:u instr/req cycles/req
set -euo pipefail
W=$(cd "$(dirname "$0")" && pwd)
arm=$1; conns=$2; prof=${3:-}
SERVER=${SERVER:-12,13,28,29}; CLIENT=${CLIENT:-14,15,30,31}; PORT=${PORT:-8080}
L=(--label agent.owner=claude --label agent.task=timer-perwait)
name=tpw-$arm
out=$W/count; mkdir -p "$out"
docker rm -f -v "$name" > /dev/null 2>&1 || true
docker run -d --rm --name "$name" "${L[@]}" --network host --user "$(id -u):$(id -g)" -e PORT=$PORT \
 --security-opt seccomp=unconfined --ulimit nofile=1048576:1048576 --cpuset-cpus "$SERVER" \
 -v "$W/arena/data/dataset.json:/data/dataset.json:ro" "timer-perwait:$arm" > /dev/null
trap 'docker rm -f -v "$name" > /dev/null 2>&1 || true' EXIT
for i in $(seq 1 100); do curl -s -m 1 -o /dev/null "http://127.0.0.1:$PORT/baseline11?a=1&b=1" && break; sleep 0.1; done
pid=$(docker inspect -f '{{.State.Pid}}' "$name")
f=$out/$arm-c$conns
gc() { docker run --rm "${L[@]}" --network host --security-opt seccomp=unconfined --ulimit memlock=-1:-1 --cpuset-cpus "$CLIENT" --ulimit nofile=1048576:1048576 \
 -v "$W/arena/requests:/requests:ro" timer-perwait:gcannon "http://localhost:$PORT" --raw /requests/async-delay.raw -c "$conns" -t 4 -d "$1" -p 1; }
# Warm: connections opened and the queue started, outside the count.
gc 3s > "$f.warm" 2>&1 || true
perf stat -x, -e "${EVENTS:-instructions:u,cycles:u}" -p "$pid" -o "$f.stat" -- sleep 13 &
sp=$!
sleep 0.5
gc 10s > "$f.gc" 2>&1 || true
wait "$sp" || true
ok=$(grep -oP '2xx=\K\d+' "$f.gc" | head -1)
ins=$(awk -F, '$3 ~ /instructions/{print $1}' "$f.stat"); cyc=$(awk -F, '$3 ~ /cycles/{print $1}' "$f.stat")
awk -v a="$arm" -v c="$conns" -v ok="$ok" -v i="$ins" -v y="$cyc" 'BEGIN{printf "%s c%s 2xx=%d instructions:u=%d cycles:u=%d instr/req=%.1f cycles/req=%.1f\n", a, c, ok, i, y, i/ok, y/ok}'
if [[ -n ${EVENTS:-} ]]; then awk -F, -v ok="$ok" '$1 ~ /^[0-9]+$/{printf "   %-32s %10.2f a request\n", $3, $1/ok}' "$f.stat"; grep -E "Latency|Throughput" "$f.gc"; fi
if [[ -n $prof ]]; then
 mkdir -p "$out/sym-$arm"
 [ -f "$out/sym-$arm/server" ] || { id=$(docker create "${L[@]}" "timer-perwait:$arm"); docker cp "$id:/server" "$out/sym-$arm/server"; docker rm -v "$id" > /dev/null; }
 perf record -q -e instructions:u -c 200003 -p "$pid" -o "$f.data" -- sleep 8 > /dev/null 2>&1 &
 rp=$!
 sleep 0.5
 gc 8s > "$f.pgc" 2>&1 || true
 wait "$rp" || true
 pok=$(grep -oP '2xx=\K\d+' "$f.pgc" | head -1)
 perf report -i "$f.data" --symfs "$out/sym-$arm" --sort dso,symbol --stdio --no-children -F overhead,sample,dso,symbol 2> /dev/null | grep -v '^#' | grep -v '^$' > "$f.flat" || true
 echo "profile: $(wc -l < "$f.flat") symbols, $pok requests in the window -> $f.flat"
fi
