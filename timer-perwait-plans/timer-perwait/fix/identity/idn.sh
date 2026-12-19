#!/bin/sh
# timer-perwait: the placement kit's build of the plan's probe, in a fresh Debian 13 container on a
# local Linux machine, at the run host's paths (/root/corten, /root/work/delaytwo): for each plan
# directory under /rc/plans named on the command line, DRYRUN=1 plan.mjs and build.sh, then the
# kit's own bin/sha256.txt is kept. No server is started and nothing is turned.
#   idn.sh <kit commit> <plan dir>...
set -u
RC=/rc; OUT=$RC/idn-out; mkdir -p "$OUT"
log() { echo "$(date -u +%H:%M:%S) $*" >>"$OUT/host.log"; }
K=$1; shift
log "START setup"
echo 'Acquire::ForceIPv4 "true";' >/etc/apt/apt.conf.d/99force-ipv4
apt-get update -q >"$OUT/setup.out" 2>&1 && apt-get install -y -q git ca-certificates >>"$OUT/setup.out" 2>&1
git config --global --add safe.directory '*'
git clone -q /src /root/corten >>"$OUT/setup.out" 2>&1 || { log "clone failed"; exit 1; }
REPO=/root/corten
git -C "$REPO" -c advice.detachedHead=false checkout -q --detach "$K" || { log "checkout failed"; exit 1; }
sh "$REPO/bench/placement/setup.sh" 1.100.1 >>"$OUT/setup.out" 2>&1 || { log "setup failed"; exit 1; }
. "$HOME/.cargo/env"
{ . /etc/os-release; echo "$PRETTY_NAME"; uname -r; RUSTUP_TOOLCHAIN=1.100.1 rustc -V; node --version; } >"$OUT/host.txt" 2>&1
W=/root/work/delaytwo; mkdir -p /root/work
for p in "$@"; do
    log "BUILD $p"
    rm -rf "$W"
    ( cd "$RC/plans/$p" && DRYRUN=1 node "$REPO/bench/placement/plan.mjs" plan.json gated delaytwo "$W" ) >"$OUT/$p-plan.out" 2>&1 || { log "FAILED plan $p"; continue; }
    ( cd "$REPO" && sh bench/placement/build.sh "$W" ) >"$OUT/$p-build.out" 2>&1
    tail -n1 "$OUT/$p-build.out" | grep -q '^BUILD-DONE' || { log "FAILED build $p"; continue; }
    cp "$W/bin/sha256.txt" "$OUT/$p-sha256.txt"
    grep -E '^(BASE|HEAD)=' "$W/plan/resolved.sh" >"$OUT/$p-commits.txt"
    log "BUILT $p: $(grep -E '^(base|head) ' "$W/bin/sha256.txt" | tr '\n' ';')"
done
chmod -R a+rwX "$OUT"
log "END"