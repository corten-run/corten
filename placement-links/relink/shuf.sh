#!/bin/bash
# shuf.sh capture <variant>: relink that variant's probe through wrap/cc, capturing the final link.
# shuf.sh link <variant> <seed>: the captured link again with LLD shuffling .text input sections.
set -uo pipefail
D=/root/dx; export PATH=$HOME/.cargo/bin:$PATH RUSTUP_TOOLCHAIN=1.100.1 ZSTD_SYS_USE_PKG_CONFIG=1 CARGO_TARGET_DIR=$D/target
case $1 in
capture)
  v=$2; rm -rf $D/cap/$v; mkdir -p $D/cap
  touch $D/v/$v/probe/src/main.rs
  (cd $D/v/$v/probe && PATH=$D/src/wrap:$PATH PLACEMENT_KIT=$D/src LINK_CAPTURE=$D/cap/$v cargo build --release > $D/out/cap-$v.log 2>&1) || { tail -20 $D/out/cap-$v.log; exit 1; }
  cmp $D/target/release/probe $D/bin/$v && echo "$v: rebuilt binary is identical" ;;
link)
  v=$2 s=$3
  node - "$D/cap/$v" "$D/bin/$v-s$s" "$s" <<'JS'
const [dir, out, seed] = process.argv.slice(2);
const { readFileSync } = require("fs"); const { spawnSync } = require("child_process");
const cap = JSON.parse(readFileSync(dir + "/args.json", "utf8")); const args = [...cap.recorded];
args[args.indexOf("-o") + 1] = out;
if (seed !== "0") args.push(`-Wl,--shuffle-sections=.text*=${seed}`);
const r = spawnSync("/usr/bin/cc", args, { cwd: cap.cwd, stdio: "inherit" }); process.exit(r.status ?? 1);
JS
  ;;
esac