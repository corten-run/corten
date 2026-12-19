#!/bin/sh
# timer-perwait: a build box for the byte-identity check, in a fresh Debian 13 container on a
# local Linux machine, at the run host's paths (/root/corten, /root/work/delaytwo). First the
# placement kit's own build (DRYRUN=1 plan.mjs, build.sh) of the plan in /rc/plans/<plan dir>,
# whose base is the placed head; its binaries, hashes and LLD maps are kept. Then, until
# /rc/variants/STOP exists, each /rc/variants/<name>.commit is built as the kit builds a side
# (the commit's tree at work/, the kit's wrapped cc, the plan's build command and environment,
# a target directory of its own), and its binary, hash and map are kept. No server is started.
#   idn2.sh <kit commit> <plan dir>
set -u
RC=/rc; OUT=$RC/idn2-out; mkdir -p "$OUT/bin" "$OUT/maps" "$RC/variants"
log() { echo "$(date -u +%H:%M:%S) $*" >>"$OUT/host.log"; }
K=$1; P=$2
log "START setup"
echo 'Acquire::ForceIPv4 "true";' >/etc/apt/apt.conf.d/99force-ipv4
echo '--ipv4' >/root/.curlrc
apt-get update -q >"$OUT/setup.out" 2>&1 && apt-get install -y -q git ca-certificates >>"$OUT/setup.out" 2>&1
git config --global --add safe.directory '*'
git clone -q /src /root/corten >>"$OUT/setup.out" 2>&1 || { log "clone failed"; exit 1; }
REPO=/root/corten
git -C "$REPO" -c advice.detachedHead=false checkout -q --detach "$K" || { log "checkout failed"; exit 1; }
sh "$REPO/bench/placement/setup.sh" 1.100.1 >>"$OUT/setup.out" 2>&1 || { log "setup failed"; exit 1; }
. "$HOME/.cargo/env"
{ . /etc/os-release; echo "$PRETTY_NAME"; uname -r; RUSTUP_TOOLCHAIN=1.100.1 rustc -V; node --version; } >"$OUT/host.txt" 2>&1
W=/root/work/delaytwo; mkdir -p /root/work
log "BUILD $P"
( cd "$RC/plans/$P" && DRYRUN=1 node "$REPO/bench/placement/plan.mjs" plan.json gated delaytwo "$W" ) >"$OUT/$P-plan.out" 2>&1 || { log "FAILED plan $P"; exit 1; }
( cd "$REPO" && sh bench/placement/build.sh "$W" ) >"$OUT/$P-build.out" 2>&1
tail -n1 "$OUT/$P-build.out" | grep -q '^BUILD-DONE' || { log "FAILED build $P"; exit 1; }
cp "$W/bin/sha256.txt" "$OUT/$P-sha256.txt"
cp "$W/bin/base" "$OUT/bin/kit-base"; cp "$W/bin/head" "$OUT/bin/kit-head"
cp "$W/maps/base.map" "$OUT/maps/kit-base.map"; cp "$W/maps/head.map" "$OUT/maps/kit-head.map"
log "BUILT $P: $(grep -E '^(base|head) ' "$W/bin/sha256.txt" | tr '\n' ';')"
. "$W/plan/resolved.sh"
variant() { # <name> <commit>
    T=$WORK/target-v-$1
    rm -rf "${WORK:?}/work" "$T" "$WORK/capture/v-$1"; mkdir -p "$WORK/work" "$WORK/capture/v-$1"
    git -C "$REPO" fetch -q origin "$2" 2>>"$OUT/v-$1.log" || git -C "$REPO" fetch -q origin 2>>"$OUT/v-$1.log"
    # shellcheck disable=SC2086
    git -C "$REPO" archive -o "$WORK/work.tar" "$2" -- $TREE || { log "v-$1: archive failed"; return; }
    tar -x -f "$WORK/work.tar" -C "$WORK/work"; rm "$WORK/work.tar"
    cp "$WORK/work/Cargo.lock" "$WORK/probe/Cargo.lock"
    (cd "$WORK/probe" && env -i PATH="$WORK/wrap:$PATH" HOME="$HOME" RUSTUP_TOOLCHAIN="$TOOLCHAIN" PLACEMENT_KIT="$KIT" LINK_CAPTURE="$WORK/capture/v-$1" CARGO_TARGET_DIR="$T" sh -c '. "$1" && exec sh -c "$2"' sh "$WORK/plan/build-env.sh" "$BUILD" >>"$OUT/v-$1.log" 2>&1) || { log "v-$1: build failed"; return; }
    cp "$T/$BINARY" "$OUT/bin/v-$1"
    node "$KIT/relink.mjs" "$WORK/capture/v-$1" "$OUT/bin/v-$1-relink" --map "$OUT/maps/v-$1.map" >>"$OUT/v-$1.log" 2>&1
    cmp -s "$OUT/bin/v-$1" "$OUT/bin/v-$1-relink" && same=relink-identical || same=RELINK-DIFFERS
    rm -f "$OUT/bin/v-$1-relink"
    log "v-$1 $2 $(sha256sum "$OUT/bin/v-$1" | cut -d' ' -f1) $(stat -c %s "$OUT/bin/v-$1") bytes $same"
    rm -rf "$T"
}
while [ ! -f "$RC/variants/STOP" ]; do
    for c in "$RC"/variants/*.commit; do
        [ -f "$c" ] || continue
        n=$(basename "$c" .commit)
        [ -f "$RC/variants/$n.done" ] && continue
        variant "$n" "$(cat "$c")"
        : >"$RC/variants/$n.done"
        chmod -R a+rwX "$OUT" "$RC/variants"
    done
    sleep 5
done
chmod -R a+rwX "$OUT" "$RC/variants"
log "END"