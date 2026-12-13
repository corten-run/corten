#!/usr/bin/env bash
# sizes.sh <corten checkout> <out file>: -Zprint-type-sizes of the Request Cost probe built
# against that checkout's crates (the release profile's optimization, no LTO, native-http1),
# run in the kit's image (rustc 1.100.1).
set -uo pipefail
src=$1 out=$2
work=$(mktemp -d)
cp -R "$src/bench/request-cost/probe" "$work/probe"
cp "$src/Cargo.lock" "$work/probe/Cargo.lock"
ln -s "$src" "$work/work"
cd "$work/probe"
RUSTC_BOOTSTRAP=1 RUSTFLAGS=-Zprint-type-sizes CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 \
  CARGO_TARGET_DIR="$work/target" cargo build --release --features native-http1 > "$out" 2> "$out.err"
echo "exit $?"
rm -rf "$work"
