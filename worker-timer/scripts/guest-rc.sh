#!/bin/bash
# Request Cost kit on a droplet of its own, as the hosted job runs it: build the probe against the
# merge base and the head of a merge commit staged as a bundle, read both parts in one directory,
# then compare.mjs's table and the native syscall report. Writes everything to /root/prof/out.
set -uo pipefail
: "${H2H_DEADLINE:?}"
cd /root/prof
exec > >(tee -a out/guest.log) 2>&1
merge=$(cat merge.txt)
echo "start $(date -u +%FT%TZ) merge $merge"
export DEBIAN_FRONTEND=noninteractive
cloud-init status --wait || test $? = 2
for i in $(seq 60); do fuser /var/lib/dpkg/lock-frontend >/dev/null 2>&1 || break; sleep 5; done
apt-get -o DPkg::Lock::Timeout=900 update -q && apt-get -o DPkg::Lock::Timeout=900 install -y -q build-essential pkg-config libzstd-dev libzstd1 valgrind libjemalloc2 iproute2 strace git curl xz-utils ca-certificates >/dev/null || { echo "apt failed"; exit 1; }
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable >/dev/null || { echo "rustup failed"; exit 1; }
. "$HOME/.cargo/env"
nodever=v$(cat node-version.txt)
curl -sSfLO "https://nodejs.org/dist/$nodever/node-$nodever-linux-x64.tar.xz"
curl -sSfL "https://nodejs.org/dist/$nodever/SHASUMS256.txt" | grep " node-$nodever-linux-x64.tar.xz\$" | sha256sum -c - || { echo "node checksum failed"; exit 1; }
tar -xJf "node-$nodever-linux-x64.tar.xz" -C /opt && export PATH="/opt/node-$nodever-linux-x64/bin:$PATH"
git clone -q https://github.com/corten-run/corten.git src || { echo "clone failed"; exit 1; }
cd src
git fetch -q ../rc.bundle "refs/exp/rc-merge:refs/exp/rc-merge" || { echo "bundle fetch failed"; exit 1; }
git -c advice.detachedHead=false checkout -q --detach "$merge"
echo "checked out $(git rev-parse HEAD): parents $(git rev-parse HEAD^1) $(git rev-parse HEAD^2)"
version=$(rustc --version); node bench/request-cost/shards.mjs compiler "$version" >/dev/null || { echo "compiler rejected: $version"; exit 1; }
{ echo "$version"; node --version; valgrind --version; nproc; lscpu | grep -E '^(Model name|CPU\(s\)|Thread|Core)'; uname -r; } > ../out/host.txt
ulimit -n 1048576
sysctl -w net.ipv4.tcp_tw_reuse=1 >/dev/null || true
builds=/root/rc; mkdir -p "$builds"
t=$(date +%s); bash bench/request-cost/job.sh build "$builds"; echo "build exit $? after $(( $(date +%s) - t ))s"
for side in base head; do echo "$side: $(cat "$builds/$side/commit") $(cat "$builds/$side/sha256" 2>/dev/null) unbuilt=$(test -e "$builds/$side/unbuilt" && echo yes || echo no)"; done
cpu=$(( $(nproc) - 1 ))
STOP_AT=$(( H2H_DEADLINE - 900 )) bash bench/request-cost/job.sh read "$builds" "$cpu"; echo "read exit $?"
node bench/request-cost/compare.mjs "$builds/base" "$builds/head" --base "$(cat "$builds/base/commit")" --head "$(cat "$builds/head/commit")" > ../out/table.md; echo "compare exit $?"
node bench/request-cost/syscalls.mjs "$builds/bin/$(cat "$builds/base/commit")" "$builds/bin/$(cat "$builds/head/commit")" "$cpu" > ../out/syscalls.md; echo "syscalls exit $?"
node bench/request-cost/bytes.mjs "$builds/bin/$(cat "$builds/base/commit")" "$builds/bin/$(cat "$builds/head/commit")" "$cpu" > ../out/bytes.md; echo "bytes exit $?"
(cd "$builds" && tar --exclude=./bin -czf /root/prof/out/readings.tgz .)
echo "end $(date -u +%FT%TZ)"
