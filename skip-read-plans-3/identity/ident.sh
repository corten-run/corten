#!/bin/sh
# The placement kit's build of plan 3's probe for the byte-identity check, in a fresh Debian 13
# container at the run hosts' paths (/root/corten, /root/work/unstaged, the plan under
# /root/corten/skip-read-plans-3/skip-read-3): DRYRUN=1 plan.mjs and build.sh of the pair plan
# (base: the new head; head: plan 3's head), then the kit's bin/sha256.txt and both unpadded
# binaries are kept. No server is started and nothing is turned.
#   ident.sh <kit commit>
set -u
RC=/rc; OUT=$RC/out; mkdir -p "$OUT"
log() { echo "$(date -u +%H:%M:%S) $*" >>"$OUT/host.log"; }
K=$1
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
P=$REPO/skip-read-plans-3/skip-read-3; mkdir -p "$P"; cp -r "$RC/plans/pair/." "$P/"
W=/root/work/unstaged; mkdir -p /root/work
log "BUILD pair"
( cd "$P" && DRYRUN=1 node "$REPO/bench/placement/plan.mjs" plan.json gated unstaged "$W" ) >"$OUT/pair-plan.out" 2>&1 || { log "FAILED plan"; exit 1; }
( cd "$REPO" && sh bench/placement/build.sh "$W" ) >"$OUT/pair-build.out" 2>&1
tail -n1 "$OUT/pair-build.out" | grep -q '^BUILD-DONE' || { log "FAILED build"; exit 1; }
cp "$W/bin/sha256.txt" "$OUT/pair-sha256.txt"
cp "$W/bin/base" "$OUT/new-head"; cp "$W/bin/head" "$OUT/plan3-head"
log "BUILT: $(grep -E '^(base|head) ' "$W/bin/sha256.txt" | tr '\n' ';')"
chmod -R a+rwX "$OUT"
log "END"