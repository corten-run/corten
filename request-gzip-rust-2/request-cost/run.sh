#!/bin/bash
# Runs inside the request-cost image: the hosted job's build, read and compare on one host.
set -uo pipefail
checkout=$2; builds=/out/builds
cd "$checkout"
export HOME=/out/home CARGO_HOME=/cargo
mkdir -p "$HOME"
export GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=safe.directory GIT_CONFIG_VALUE_0='*'
{ rustc -Vv; node --version; valgrind --version; nproc; } > /out/tools.log 2>&1
bash bench/request-cost/job.sh build "$builds" > /out/build.log 2>&1; echo "build exit $?" >> /out/status
export STOP_AT=$(($(date +%s) + 4 * 3600))
cpu=$1
bash bench/request-cost/job.sh read "$builds" "$cpu" --reuse-identical > /out/read.log 2>&1; echo "read exit $?" >> /out/status
printf 'Request path: counted\n' > /out/description.md
node bench/request-cost/compare.mjs "$builds/base" "$builds/head" --description /out/description.md --base "$(cat $builds/base/commit)" --head "$(cat $builds/head/commit)" --collection "$builds/collection" --source-commits > /out/table.md 2> /out/compare.err; echo "compare exit $?" >> /out/status
echo done >> /out/status
