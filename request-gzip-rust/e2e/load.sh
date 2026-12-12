#!/bin/bash
# usage: load.sh <label> <conns> <dur> -> prints label, responses, cpu_us/resp, bytes
D=$(cd "$(dirname "$0")" && pwd)
N=gzr-srv
LCPU=${LCPU:-14,15,30,31}
id=$(docker inspect -f '{{.Id}}' $N)
cg=/sys/fs/cgroup/system.slice/docker-$id.scope
R=/w/requests
args="http://127.0.0.1:8080 --raw $R/json-gzip-25.raw,$R/json-gzip-40.raw,$R/json-gzip-50.raw -c $2 -t ${LT:-4} -d $3 -p 1 -r 25"
# warmup
docker run --rm --network container:$N --cpuset-cpus=$LCPU -v $D:/w:ro --ulimit nofile=1048576:1048576 --security-opt seccomp=unconfined arena-h2h:gcannon $args -d 3s >/dev/null 2>&1
read u0 us0 sy0 < <(awk '/usage_usec|user_usec|system_usec/{printf "%s ", $2}' $cg/cpu.stat)
[ -n "$PERF" ] && { (sleep 2; sudo perf record -q -F 1999 -C ${SCPU:-12,13,28,29} -o $D/runs/$1.perf.data -- sleep ${PERFS:-4}) &}
out=$(docker run --rm --network container:$N --cpuset-cpus=$LCPU -v $D:/w:ro --ulimit nofile=1048576:1048576 --security-opt seccomp=unconfined arena-h2h:gcannon $args 2>&1)
read u1 us1 sy1 < <(awk '/usage_usec|user_usec|system_usec/{printf "%s ", $2}' $cg/cpu.stat); wait
echo "$out" > $D/runs/$1.txt
echo "cpu_usec $((u1-u0)) user $((us1-us0)) sys $((sy1-sy0))" >> $D/runs/$1.txt
echo "== $1"; echo "$out" | grep -E "requests in|Bandwidth|Reconn|Latency "; tail -1 $D/runs/$1.txt
