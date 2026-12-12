#!/bin/sh
# sh build.sh <commit> <directory>: builds the probe against Corten as it is at <commit>, a
# release build with the repository's profile, and leaves it at <directory>/bin/<commit>, with
# the build's switch capability at <directory>/bin/<commit>.own-http1.
#
# <directory>, which must be outside the checkout and any git repository, gets the commit's tree
# at work/ (what a build of the crates reads) and a copy of probe/ beside it with the commit's
# Cargo.lock, so the probe is built against that commit's Corten with that commit's locked
# crates, whatever this checkout has checked out. Use one <directory> for every commit of a
# comparison, one build after another: where a crate is built is part of the binary (README.md,
# What a count is not). zstd is linked from the system's libzstd, as the image `corten new`
# writes links it (pkg-config and libzstd-dev). A build that fails leaves no bin/<commit>.
set -eu
export LC_ALL=C
unset PROBE_REQUESTED_BYTES

usage() { echo "usage: sh build.sh <commit> <directory> [--strict-pipelining]" >&2; exit 2; }
features=own-http1
native_features=native-http1
suffix=
case $# in
    2) ;;
    3) [ "$3" = --strict-pipelining ] || usage
       features=own-http1,strict-pipelining
       native_features=native-http1,strict-pipelining
       suffix=-strict ;;
    *) usage ;;
esac
here=$(cd "$(dirname "$0")" && pwd -P)
root=$(cd "$(git -C "$here" rev-parse --show-toplevel)" && pwd -P)
commit=$(git -C "$root" rev-parse --verify "$1^{commit}")

# work/ and probe/ under <directory> are removed and written again. Inside the checkout that
# probe/ can be the kit's own, and inside another checkout of the repository that one's, so a
# directory inside this checkout or any git repository is refused before anything is made: by
# the nearest directory above it that exists, when it does not yet.
above=$2
until [ -d "$above" ]; do above=$(dirname "$above"); done
above=$(cd "$above" && pwd -P)
case "$above/" in "$root"/*) echo "build.sh: $2 is inside the checkout: give a directory outside it" >&2; exit 2 ;; esac
# git says so for a repository it will read. One it will not read, as another user's (a checkout
# mounted into a container run as root), it reports as none, so a `.git` entry in the directory
# or in one above it is a repository as well.
repository() {
    git -C "$1" rev-parse --git-dir > /dev/null 2>&1 && return 0
    at=$1
    while :; do
        if [ -e "$at/.git" ] || [ -L "$at/.git" ]; then return 0; fi
        up=$(dirname "$at")
        [ "$up" != "$at" ] || return 1
        at=$up
    done
}
if repository "$above"; then echo "build.sh: $2 is inside a git repository: give a directory outside any" >&2; exit 2; fi
mkdir -p "$2"
directory=$(cd "$2" && pwd -P)
# Nor may the checkout be in what is removed.
case "$root/" in "$directory"/work/* | "$directory"/probe/*) echo "build.sh: the checkout is inside $2/work or $2/probe" >&2; exit 2 ;; esac
mkdir -p "$directory/bin"

# The binary of an earlier build of this commit goes too: a build that fails leaves none.
rm -rf "$directory/work" "$directory/probe" "$directory/bin/$commit$suffix" "$directory/bin/$commit$suffix.own-http1"
mkdir "$directory/work"
# -m: every file is as new as this build, so cargo builds the crates again; with the commit's
# own times a commit older than the last one built here would be taken for already built.
git -C "$root" archive "$commit" Cargo.toml Cargo.lock README.md crates docs | tar -x -m -C "$directory/work"
cp -R "$here/probe" "$directory/probe"
cp "$directory/work/Cargo.lock" "$directory/probe/Cargo.lock"

build() (cd "$directory/probe" && CARGO_TARGET_DIR="$directory/target" ZSTD_SYS_USE_PKG_CONFIG=1 cargo build --release "$@")
# Only a compiler error at the probe's own call saying the method is absent permits a retry.
status=0
build --features "$features" --message-format=json > "$directory/probe/build.json" || status=$?
diagnostic=0
(cd "$directory/probe" && node "$here/build-output.mjs" build.json) || diagnostic=$?
rm "$directory/probe/build.json"
if [ "$status" = 0 ] && [ "$diagnostic" = 0 ]; then
    capability=with
elif [ "$status" = 101 ] && [ "$diagnostic" = 10 ]; then
    echo "the commit's Corten has no App::own_http1: retrying without the probe's own-http1 feature"
    cp "$directory/work/Cargo.lock" "$directory/probe/Cargo.lock"
    build
    capability=$(
        unset HOSTS PROBE_ALLOCATOR PROBE_IDLE_MEMORY PROBE_OWN_HTTP1 PROBE_ACCESS_LOG
        "$directory/target/release/probe" 0 detect-mode
    )
    case "$capability" in
        native) build --features "$native_features" ;;
        without) [ -z "$suffix" ] || { echo "strict pipelining needs the native connection" >&2; exit 1; } ;;
        *) echo "build.sh: invalid default connection proof" >&2; exit 1 ;;
    esac
else
    if [ -n "$suffix" ]; then
        echo "build.sh: --strict-pipelining build failed (requires App::strict_pipelining); not retrying" >&2
    else
        echo "build.sh: the feature-on build failed without establishing that App::own_http1 is absent" >&2
    fi
    [ "$status" = 0 ] && exit 1
    exit "$status"
fi

# Cargo rewrites the copied lock file for the probe's own crates (--locked would refuse the copy,
# which names the whole workspace). Nothing it kept may be a version the commit's does not have.
# Names and versions are all that is compared: a crate of a locked name and version that came
# from another source, or with another checksum, is not noticed.
versions() { awk -F'"' '$1 == "name = " { name = $2 } $1 == "version = " { print name, $2 }' "$1" | sort -u; }
versions "$directory/work/Cargo.lock" > "$directory/locked.txt"
other=$(versions "$directory/probe/Cargo.lock" | grep -v '^request-cost-probe ' | comm -23 - "$directory/locked.txt")
rm "$directory/locked.txt"
[ -z "$other" ] || { echo "build.sh: built with versions the commit's Cargo.lock does not have:" >&2; echo "$other" >&2; exit 1; }

# Check the actual connection on each setting before publishing a capable probe for counting.
# The strict check also requires its flush-boundary assertion to reject default batching.
if [ "$capability" != without ]; then
    (
        unset HOSTS PROBE_ALLOCATOR PROBE_IDLE_MEMORY PROBE_OWN_HTTP1 PROBE_ACCESS_LOG
        proof() {
            detected=$("$directory/target/release/probe" 0 check-mode) || return
            [ "$detected" = "$1" ] || { echo "build.sh: expected $1 connection proof, got $detected" >&2; return 1; }
        }
        if [ "$capability" = native ]; then proof native; else proof without; fi
        PROBE_OWN_HTTP1=1 proof native
        if [ -n "$suffix" ]; then
            PROBE_OWN_HTTP1=1 "$directory/target/release/probe" 0 check-mode --strict-pipelining
        fi
    )
fi

printf '%s\n' "$capability" > "$directory/bin/$commit$suffix.own-http1"
cp "$directory/target/release/probe" "$directory/bin/$commit$suffix" || {
    rm -f "$directory/bin/$commit$suffix" "$directory/bin/$commit$suffix.own-http1"
    exit 1
}
echo "built $directory/bin/$commit$suffix ($capability own-http1)"
