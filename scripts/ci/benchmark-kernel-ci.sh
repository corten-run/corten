#!/bin/bash
# Disposable local kernel fixtures only, never an official campaign or provider.
set -euo pipefail
test "$(id -u)" = 0
test "$(uname -s)" = Linux
test "$#" = 2
node=$(realpath "$1")
checkout=$(realpath "$2")
test -x "$node"
cd "$checkout"
docker info >/dev/null
image=$("$node" --input-type=module -e 'import {nodeImage} from "./bench/json-api/contract.mjs"; console.log(nodeImage)')
docker pull "$image"
nonce=$("$node" --input-type=module -e 'import {randomBytes} from "node:crypto"; console.log(randomBytes(8).toString("hex"))')
task="corten-evidence-kernel-$nonce"
work=$(mktemp -d)
trap 'case "$work" in /tmp/tmp.*) rm -r -- "$work" ;; *) exit 2 ;; esac' EXIT
"$node" scripts/ci/benchmark-mixed-mount-smoke.mjs "$image" "$task-mixed-mount" "$work"
