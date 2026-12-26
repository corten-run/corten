#!/bin/sh
# sh build-cost.sh <commit> <directory>: what a cold build of the probe against Corten at
# <commit> costs. It runs build.sh in a <directory> that has no target/ yet, and prints one line
# of JSON: the commit, the seconds build.sh took and the bytes of the binary it left at
# <directory>/bin/<commit>, which is not stripped. build.sh's own lines go to stderr.
#
# The seconds are wall time on this machine, read to the second: a figure to compare two commits
# built here one after the other, each in a directory of its own, with the crates already
# downloaded (cargo fetch in the first directory's probe/ before the second build, or a build of
# either commit before both). They hold everything build.sh does: the probe's build with its
# own-http1 feature, and for a commit without App::own_http1 the builds that follow it. The
# bytes do not depend on the machine's load, but where a crate is built is part of the binary
# (README.md, What a count is not): give both directories names of one length, and expect two
# builds of one commit to differ by a few hundred bytes.
set -eu
export LC_ALL=C

[ $# = 2 ] || { echo "usage: sh build-cost.sh <commit> <directory>" >&2; exit 2; }
here=$(cd "$(dirname "$0")" && pwd -P)
commit=$(git -C "$here" rev-parse --verify "$1^{commit}")
if [ -e "$2/target" ] || [ -L "$2/target" ]; then
    echo "build-cost.sh: $2/target exists: a cold build starts without one" >&2
    exit 2
fi
began=$(date +%s)
sh "$here/build.sh" "$commit" "$2" >&2
ended=$(date +%s)
bytes=$(wc -c < "$2/bin/$commit")
printf '{"kind":"build","commit":"%s","seconds":%d,"bytes":%d}\n' "$commit" "$((ended - began))" "$bytes"
