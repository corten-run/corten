#!/usr/bin/env bash
# timer-fix3: runs rc-inner.sh in a labelled, self-removing container of the request-cost image,
# then the report-only syscall and bytes diagnostics in a second one with strace added.
set -u
TF3=${TF3:?a scratch directory outside any git repository}
mkdir -p "$TF3/rc-out"
docker run --rm --label agent.owner=claude --label agent.task=timer-fix3 --user 1000:1000 \
  -e HOME=/tmp -e CARGO_HOME=/cargo -e WT="$TF3/rc-merge" -e TF3="$TF3" -e CPU="${CPU:-30}" \
  -v "$HOME/.cargo:/cargo" -v "$TF3:$TF3" -w "$TF3" \
  i2644-request-cost:latest bash "$TF3/rc-inner.sh" > "$TF3/rc-out/container.log" 2>&1
echo "inner $?" >> "$TF3/rc-out/status"
docker run --rm --label agent.owner=claude --label agent.task=timer-fix3 --cap-add SYS_PTRACE \
  -e TF3="$TF3" -e CPU="${CPU:-30}" -v "$TF3:$TF3" -w "$TF3/rc-merge" \
  i2644-request-cost:latest bash -c '
    B=$TF3/rc-builds; out=$TF3/rc-out
    (apt-get update -q && apt-get install -y -q strace libjemalloc2 libzstd1) > "$out/apt.log" 2>&1; echo "apt $?" >> "$out/status"
    ulimit -n 1048576
    node bench/request-cost/syscalls.mjs "$B/bin/$(cat "$B/base/commit")" "$B/bin/$(cat "$B/head/commit")" "$CPU" > "$out/syscalls.md" 2> "$out/syscalls.err"; echo "syscalls $?" >> "$out/status"
    node bench/request-cost/bytes.mjs "$B/bin/$(cat "$B/base/commit")" "$B/bin/$(cat "$B/head/commit")" "$CPU" > "$out/bytes.md" 2> "$out/bytes.err"; echo "bytes $?" >> "$out/status"
    { rustc --version 2>/dev/null; node --version; valgrind --version; nproc; uname -r; } > "$out/host.txt" 2>&1
    chown -R 1000:1000 "$out"
  ' >> "$TF3/rc-out/container.log" 2>&1
echo "reports $?" >> "$TF3/rc-out/status"
echo ALLDONE >> "$TF3/rc-out/status"