#!/bin/sh
# drive.sh <tag with the plan>: both gated parts, one after the other, on this host
set -u
T=${1:?tag}; D=/root/pl; mkdir -p $D; echo running > $D/status; cd /root
command -v git >/dev/null || { apt-get -o DPkg::Lock::Timeout=600 update -q && apt-get -o DPkg::Lock::Timeout=600 install -y -q git ca-certificates; } > $D/git.out 2>&1
git clone -q https://github.com/corten-run/corten.git corten || { echo clone-failed > $D/status; exit 1; }
cd corten && git fetch -q --tags origin && git checkout -q --detach "$T" || { echo checkout-failed > $D/status; exit 1; }
git rev-parse HEAD > $D/kit.txt
for c in $(sed -n 's/.*"\(base\|head\)": "\([0-9a-f]*\)".*/\2/p' stale-windows-plans/stale-windows/plan.json); do git fetch -q origin $c; git cat-file -e $c^{commit} || { echo missing-$c > $D/status; exit 1; }; done
sh bench/placement/setup.sh 1.100.1 > $D/setup.out 2>&1
grep -q SETUP-DONE $D/setup.out || { echo setup-failed > $D/status; exit 1; }
. /root/.cargo/env
{ date -u; uname -r; lscpu; } > $D/host.txt; sh bench/placement/run.sh --host-id > $D/host-id.txt 2>&1
P=/root/corten/stale-windows-plans/stale-windows/plan.json
cd bench/placement
for w in kept plain; do
  echo "dry $w $(date -u +%H:%M:%S)" >> $D/times
  DRYRUN=1 node plan.mjs $P gated $w $D/dry-$w > $D/dry-$w.out 2>&1 && sh build.sh $D/dry-$w >> $D/dry-$w.out 2>&1 && . $D/dry-$w/plan/resolved.sh && sh verify.sh $D/dry-$w $D/dry-$w-verify >> $D/dry-$w.out 2>&1 || { echo dry-$w-failed > $D/status; exit 1; }
done
for w in kept plain; do
  echo "build $w $(date -u +%H:%M:%S)" >> $D/times
  node plan.mjs $P gated $w $D/$w > $D/$w-plan.out 2>&1 && sh build.sh $D/$w > $D/$w-build.out 2>&1 || { echo build-$w-failed > $D/status; exit 1; }
  echo "run $w $(date -u +%H:%M:%S)" >> $D/times
  sh run.sh $D/$w > $D/$w-run.out 2>&1; echo "$w $?" >> $D/exits
done
echo "end $(date -u +%H:%M:%S)" >> $D/times; echo done > $D/status
