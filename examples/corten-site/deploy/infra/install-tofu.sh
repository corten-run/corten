#!/usr/bin/env bash
# Installs OpenTofu on a runner: the Linux amd64 archive of release $TOFU_VERSION, and only if its
# SHA-256 is $TOFU_SHA256, the digest the Site machine workflow pins beside the version. Used by
# both of that workflow's jobs, which have no other way to install OpenTofu.
#   TOFU_VERSION=1.13.11 TOFU_SHA256=<digest> RUNNER_TEMP=/tmp GITHUB_PATH=/dev/null bash install-tofu.sh
# ../README.md says why the digest is pinned here, and how it changes with a version.
set -euo pipefail

: "${TOFU_VERSION:?}" "${TOFU_SHA256:?}" "${RUNNER_TEMP:?}" "${GITHUB_PATH:?}"
[[ $TOFU_VERSION =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "TOFU_VERSION is not a release version: $TOFU_VERSION" >&2; exit 1; }
[[ $TOFU_SHA256 =~ ^[0-9a-f]{64}$ ]] || { echo "TOFU_SHA256 is not a lowercase SHA-256 digest." >&2; exit 1; }

archive=tofu_${TOFU_VERSION}_linux_amd64.zip
work=$(mktemp -d "$RUNNER_TEMP/tofu.XXXXXX")
curl -fsSL --proto '=https' --tlsv1.2 --retry 3 --max-time 120 -o "$work/$archive" \
  "https://github.com/opentofu/opentofu/releases/download/v$TOFU_VERSION/$archive"
# Nothing is unpacked, and nothing is put on the PATH, before this passes.
# In its directory, so that no character of RUNNER_TEMP is read as part of the checksum line.
if ! (cd "$work" && printf '%s  %s\n' "$TOFU_SHA256" "$archive" | sha256sum --check --strict --status); then
  echo "Refusing OpenTofu $TOFU_VERSION: $archive does not have the SHA-256 the workflow pins." >&2
  exit 1
fi
install -d "$work/bin"
unzip -q "$work/$archive" tofu -d "$work/bin"
echo "$work/bin" >> "$GITHUB_PATH"
echo "Installed OpenTofu $TOFU_VERSION from an archive with SHA-256 $TOFU_SHA256."
