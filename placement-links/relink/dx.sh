#!/bin/bash
# dx.sh: diagnosis helpers on the droplet. Sources in /root/dx/src/<variant>.tar.
set -uo pipefail
D=/root/dx; export PATH=$HOME/.cargo/bin:$PATH RUSTUP_TOOLCHAIN=1.100.1 ZSTD_SYS_USE_PKG_CONFIG=1 CARGO_TARGET_DIR=$D/target
build() { # build <variant>: probe against that tree -> $D/bin/<variant>
  v=$1; rm -rf $D/v/$v; mkdir -p $D/v/$v/work $D/v/$v/probe $D/bin
  tar -xf $D/src/$v.tar -C $D/v/$v/work
  tar -xf $D/src/probe.tar -C $D/v/$v/probe
  cp $D/v/$v/work/Cargo.lock $D/v/$v/probe/Cargo.lock
  [ -f $D/src/$v.sh ] && (cd $D/v/$v/work && bash $D/src/$v.sh)
  (cd $D/v/$v/probe && cargo build --release > $D/out/build-$v.log 2>&1) || { echo "build $v failed"; tail -20 $D/out/build-$v.log; return 1; }
  cp $D/target/release/probe $D/bin/$v; sha256sum $D/bin/$v | tee -a $D/out/bins.sha256
}
start() { # start <bin> <port>: one per-core worker on CPU 2, as the plan's start command
  PORT=$2 BIN=$1 taskset -c 2 env LD_PRELOAD=libjemalloc.so.2 MALLOC_CONF=background_thread:true,tcache_max:65536 PROBE_ALLOCATOR=jemalloc $1 $2 1 2>>$D/out/serve.log &
  spid=$!
  local j; for j in $(seq 100); do curl -fsS -o /dev/null http://127.0.0.1:$2/api/json && { ss -ltnpH "sport = :$2" | grep -q "pid=$spid," && return 0; echo "port $2 is not $spid"; return 1; }; sleep 0.05; done
  echo "server $1 did not answer"; return 1
}
stopsrv() { kill $spid 2>/dev/null; wait $spid 2>/dev/null; }
turn() { # turn <variant> <events> <tag>: fresh server, 1 s warm-up, then perf stat over a 3 s wrk turn
  local v=$1 ev=$2 tag=$3 port=18081 req; local o=$D/out/turns/$tag; mkdir -p $D/out/turns
  start $D/bin/$v $port || return 1
  PLACEMENT_REQUEST_PORT=$port taskset -c 4,5 wrk -t2 -c64 -d1s -s $D/src/request.lua http://127.0.0.1:$port/api/json > /dev/null 2>&1
  perf stat -x, -e "$ev" -p $spid -o $o.perf -- sleep 3.4 &
  ppid=$!; sleep 0.2
  PLACEMENT_REQUEST_PORT=$port taskset -c 4,5 wrk -t2 -c64 -d3s -s $D/src/request.lua http://127.0.0.1:$port/api/json > $o.wrk 2>&1
  wait $ppid; stopsrv
  req=$(awk '/^RESULT/{print $2}' $o.wrk)
  awk -F, -v v=$v -v tag=$tag -v req=$req '/^[0-9]/{printf "%s %s %s %.2f %s\n", tag, v, $3, $1/req, $5}' $o.perf >> $D/out/rows.txt
}
rounds() { # rounds <n> <events> <prefix> <variants...>: alternated, order rotated each round
  local n=$1 ev=$2 p=$3 r i k vv; shift 3; local vs=("$@"); k=${#vs[@]}
  for ((r=1; r<=n; r++)); do for ((i=0; i<k; i++)); do vv=${vs[$(( (i+r) % k ))]}; turn $vv "$ev" $p-$r-$vv; done; done
}
mturn() { # mturn <variant> <events> <tag>: two per-core workers on CPUs 2,3, plain GET /api/json
  local v=$1 ev=$2 tag=$3 port=18082 req j; local o=$D/out/turns/$tag; mkdir -p $D/out/turns
  taskset -c 2,3 env LD_PRELOAD=libjemalloc.so.2 MALLOC_CONF=background_thread:true,tcache_max:65536 PROBE_ALLOCATOR=jemalloc $D/bin/$v $port 2>>$D/out/serve.log &
  spid=$!
  for j in $(seq 100); do curl -fsS -o /dev/null http://127.0.0.1:$port/api/json && break; sleep 0.05; done
  ss -ltnpH "sport = :$port" | grep -q "pid=$spid," || { echo "port $port is not $spid"; stopsrv; return 1; }
  taskset -c 4,5 wrk -t2 -c64 -d1s -s $D/src/plain.lua http://127.0.0.1:$port/api/json > /dev/null 2>&1
  perf stat -x, -e "$ev" -p $spid -o $o.perf -- sleep 3.4 &
  ppid=$!; sleep 0.2
  taskset -c 4,5 wrk -t2 -c64 -d3s -s $D/src/plain.lua http://127.0.0.1:$port/api/json > $o.wrk 2>&1
  wait $ppid; stopsrv
  req=$(awk '/^RESULT/{print $2}' $o.wrk)
  awk -F, -v v=$v -v tag=$tag -v req=$req '/^[0-9]/{printf "%s %s %s %.2f %s\n", tag, v, $3, $1/req, $5}' $o.perf >> $D/out/rows.txt
  echo "$tag $v reqps $(awk -v r=$req 'BEGIN{printf "%.0f", r/3}') -" >> $D/out/rows.txt
}
mrounds() { # mrounds <n> <events> <prefix> <variants...>
  local n=$1 ev=$2 p=$3 r i k vv; shift 3; local vs=("$@"); k=${#vs[@]}
  for ((r=1; r<=n; r++)); do for ((i=0; i<k; i++)); do vv=${vs[$(( (i+r) % k ))]}; mturn $vv "$ev" $p-$r-$vv; done; done
}
"$@"