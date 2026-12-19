#!/usr/bin/env bash
# Build host: release builds (no PGO) of the arena entry for each arm, one at a time, while IO pressure
# (full avg60) is under 25, then one runtime image per arm, gcannon, and a saved archive.
# accept-backlog round 2's and handshake-budget's build.sh with this lane's arms and labels. The entry
# chooses its runtime by PER_CORE and serves plain HTTP on 8080 and TLS on corten::listeners(8081).
# Crates are vendored on the host (its Cargo cache); the build container runs offline.
# Usage: build.sh <work dir> <arm>=<commit>... (the work dir holds corten/, entry/, gcannon/Dockerfile)
set -euo pipefail
W=$(realpath "$1"); shift; cd "$W"
declare -A SHA=(); ARMS=()
for a in "$@"; do ARMS+=("${a%%=*}"); SHA[${a%%=*}]=$(git -C corten rev-parse "${a#*=}^{commit}"); done
L=(--label agent.owner=claude --label agent.task=fd-pregrow)
wait_io() {
 while :; do
  p=$(awk '/^full/{split($3,a,"=");print a[2]}' /proc/pressure/io)
  awk -v p="$p" 'BEGIN{exit !(p<25)}' && break
  echo "io full avg60 $p; waiting"; sleep 60
 done
}
for arm in "${ARMS[@]}"; do
 rm -rf "ctx-$arm"; mkdir -p "ctx-$arm/app/src" "ctx-$arm/out" "ctx-$arm/app/.cargo"
 git -C corten archive --format=tar --prefix=corten/ "${SHA[$arm]}" | tar -x -C "ctx-$arm"
 cp entry/Cargo.toml entry/Cargo.lock "ctx-$arm/app/"; cp entry/src/main.rs "ctx-$arm/app/src/"
 sed -i 's#path = "/corten/crates/corten"#path = "../corten/crates/corten"#' "ctx-$arm/app/Cargo.toml"
 grep -q 'path = "../corten/crates/corten"' "ctx-$arm/app/Cargo.toml"
 (cd "ctx-$arm/app" && CARGO_HTTP_MULTIPLEXING=false timeout 900 ~/.cargo/bin/cargo vendor vendor > .cargo/config.toml 2> vendor.log; grep -q vendored-sources .cargo/config.toml)
 echo "$arm ${SHA[$arm]}" | tee "ctx-$arm/ARM"
done
for arm in "${ARMS[@]}"; do
 wait_io
 echo "build $arm (io full avg60 $p) $(date -uIs)"; start=$(date +%s)
 docker run --rm --network none "${L[@]}" \
  -v "$W/ctx-$arm":/ctx -e CARGO_BUILD_JOBS=8 -e CARGO_TARGET_DIR=/target rust:1-trixie bash -euo pipefail -c '
   cd /ctx/app && cargo build --release --locked --offline
   cp /target/release/httparena-corten /ctx/out/server && cp /ctx/app/Cargo.lock /ctx/out/server.lock
   chmod a+rw /ctx/out/server /ctx/out/server.lock' > "build-$arm.log" 2>&1 || { echo "build $arm failed"; tail -30 "build-$arm.log"; exit 1; }
 cat > "ctx-$arm/out/Dockerfile" <<'EOF'
FROM debian:trixie-slim
RUN apt-get -o Acquire::ForceIPv4=true update && apt-get -o Acquire::ForceIPv4=true install -y --no-install-recommends libjemalloc2 && rm -rf /var/lib/apt/lists/*
ENV LD_PRELOAD=libjemalloc.so.2
ENV MALLOC_CONF=background_thread:true,tcache_max:524288
COPY server /server
COPY server.lock /server.lock
ENV HOST=0.0.0.0
CMD ["/server"]
EOF
 docker build --network host "${L[@]}" -t "fd-pregrow:$arm" "ctx-$arm/out" >> "build-$arm.log" 2>&1
 echo "built fd-pregrow:$arm in $(( $(date +%s) - start ))s: $(docker image inspect -f '{{.Id}}' "fd-pregrow:$arm") server $(sha256sum "ctx-$arm/out/server" | cut -c1-16)"
done
