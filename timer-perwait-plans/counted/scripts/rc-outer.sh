#!/usr/bin/env bash
# timer-perwait: runs rc-inner.sh in a labelled, self-removing container of the request-cost image,
# then the report-only syscall and bytes diagnostics in a second one with strace added.
set -u
S=${S:?a scratch directory outside any git repository}
mkdir -p "$S/rc-out"
docker run --rm --label agent.owner=claude --label agent.task=timer-perwait --user 1000:1000 \
  -e HOME=/tmp -e CARGO_HOME=/cargo -e WT="$S/rc-merge" -e S="$S" -e CPU="${CPU:-30}" \
  -v "$HOME/.cargo:/cargo" -v "$S:$S" -w "$S" \
  i2644-request-cost:latest bash "$S/rc-inner.sh" > "$S/rc-out/container.log" 2>&1
echo "inner $?" >> "$S/rc-out/status"
# strace, jemalloc and zstd are installed beforehand into a derived image over the host's network
# (this machine's bridge network stalls on the package mirror); the counts run on the bridge.
docker rm -f timer-perwait-strace >/dev/null 2>&1
docker run --name timer-perwait-strace --network host --label agent.owner=claude --label agent.task=timer-perwait \
  i2644-request-cost:latest bash -c 'apt-get update -q && apt-get install -y -q strace libjemalloc2 libzstd1' > "$S/rc-out/apt.log" 2>&1
echo "apt $?" >> "$S/rc-out/status"
docker commit timer-perwait-strace timer-perwait:rc-strace >/dev/null && docker rm timer-perwait-strace >/dev/null
docker run --rm --label agent.owner=claude --label agent.task=timer-perwait --cap-add SYS_PTRACE \
  -e S="$S" -e CPU="${CPU:-30}" -v "$S:$S" -w "$S/rc-merge" \
  timer-perwait:rc-strace bash -c '
    B=$S/rc-builds; out=$S/rc-out
    ulimit -n 1048576
    node bench/request-cost/syscalls.mjs "$B/bin/$(cat "$B/base/commit")" "$B/bin/$(cat "$B/head/commit")" "$CPU" > "$out/syscalls.md" 2> "$out/syscalls.err"; echo "syscalls $?" >> "$out/status"
    node bench/request-cost/bytes.mjs "$B/bin/$(cat "$B/base/commit")" "$B/bin/$(cat "$B/head/commit")" "$CPU" > "$out/bytes.md" 2> "$out/bytes.err"; echo "bytes $?" >> "$out/status"
    { rustc --version 2>/dev/null; node --version; valgrind --version; nproc; uname -r; } > "$out/host.txt" 2>&1
    chown -R 1000:1000 "$out"
  ' >> "$S/rc-out/container.log" 2>&1
echo "reports $?" >> "$S/rc-out/status"
echo ALLDONE >> "$S/rc-out/status"