#!/bin/bash
# usage: srv.sh start <arm> <cpuset> | stop
set -e
D=$(cd "$(dirname "$0")" && pwd)
N=gzr-srv
if [ "$1" = stop ]; then docker rm -f -v $N >/dev/null 2>&1 || true; exit 0; fi
docker rm -f -v $N >/dev/null 2>&1 || true
docker run -d --name $N -p 127.0.0.1:18080:8080 \
  --security-opt seccomp=unconfined --ulimit memlock=-1:-1 --ulimit nofile=1048576:1048576 \
  -v $D/data/dataset.json:/data/dataset.json:ro -v $D/data/static:/data/static:ro -v $D/certs:/certs:ro \
  ${BIN:+-v $BIN:/server:ro} --cpuset-cpus="$3" ${IMG:-arena-h2h:$2} >/dev/null
for i in $(seq 1 50); do curl -s -o /dev/null http://127.0.0.1:18080/json/1?m=1 && break; sleep 0.2; done
echo started $2 ${BIN} on $3
