#!/usr/bin/env bash
# What install-tofu.sh installs and refuses, with a stand-in for curl that hands over a file in
# place of the release's archive. Run by the Site machine workflow's check, as any user:
#   bash examples/corten-site/deploy/infra/install-tofu.test.sh
# Needs python3 (it makes the archive) and unzip, which the runner has.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
t=$(mktemp -d)
trap 'rm -rf "$t"' EXIT
install -d "$t/bin" "$t/real" "$t/tmp"

# An archive as the release has: the tofu binary, here a script that says its version, and a licence.
printf '#!/bin/sh\necho "OpenTofu v1.2.3"\n' > "$t/real/tofu"
chmod +x "$t/real/tofu"
echo licence > "$t/real/LICENSE"
(cd "$t/real" && python3 -m zipfile -c "$t/release.zip" tofu LICENSE)
good=$(sha256sum "$t/release.zip" | cut -d ' ' -f 1)

# curl: writes $FAKE_ARCHIVE where -o says, or fails as `curl -f` does, and says what it was asked.
cat > "$t/bin/curl" << 'EOF'
#!/bin/bash
out=
while [ $# -gt 1 ]; do
  case $1 in
    -o) out=$2; shift 2 ;;
    *) shift ;;
  esac
done
echo "$1" > "$FAKE_ASKED"
[ -z "${FAKE_FAIL:-}" ] || exit 22
cp "$FAKE_ARCHIVE" "$out"
EOF
chmod +x "$t/bin/curl"

# Runs the script as the workflow does; the status is what it exits with, in $status.
run() {
  : > "$t/path"
  : > "$t/asked"
  rm -rf "$t/tmp" && install -d "$t/tmp"
  status=0
  PATH="$t/bin:$PATH" FAKE_ASKED="$t/asked" FAKE_ARCHIVE="${archive:-$t/release.zip}" RUNNER_TEMP="$t/tmp" \
    GITHUB_PATH="$t/path" TOFU_VERSION=1.2.3 TOFU_SHA256="$1" bash "$here/install-tofu.sh" > "$t/out" 2>&1 || status=$?
}
fail() { echo "FAIL: $1" >&2; cat "$t/out" >&2; exit 1; }
unpacked() { [ -n "$(find "$t/tmp" -name tofu)" ]; }

# The archive with the pinned digest is installed, and was asked for at the release's address.
run "$good"
[ "$status" = 0 ] || fail "an archive with the pinned digest was refused"
bin=$(cat "$t/path")
[ "$("$bin/tofu" version)" = "OpenTofu v1.2.3" ] || fail "the installed tofu is not the archive's"
grep -qx 'https://github.com/opentofu/opentofu/releases/download/v1.2.3/tofu_1.2.3_linux_amd64.zip' "$t/asked" || fail "the archive was asked for at $(cat "$t/asked")"

# An archive with another digest is refused before anything is unpacked or put on the PATH.
printf 'not what was pinned' > "$t/other.zip"
archive="$t/other.zip" run "$good"
[ "$status" != 0 ] || fail "an archive with another digest was installed"
grep -q 'does not have the SHA-256' "$t/out" || fail "a mismatch was refused for another reason"
! unpacked && [ ! -s "$t/path" ] || fail "a mismatched archive was unpacked or put on the PATH"

# The same holds for a digest of the real archive that is not the one pinned, and for one that is
# not a digest at all (a missing pin is not a pass).
archive="$t/release.zip" run "$(printf '%064d' 0)"
[ "$status" != 0 ] && [ ! -s "$t/path" ] || fail "an archive was installed under another pinned digest"
grep -q 'does not have the SHA-256' "$t/out" || fail "another pinned digest was refused for another reason"
run ""
[ "$status" != 0 ] && [ ! -s "$t/path" ] && grep -q 'TOFU_SHA256' "$t/out" || fail "an empty pin was taken, or refused for another reason"
for bad in "${good^^}" "${good:1}" "sha256:$good"; do
  run "$bad"
  [ "$status" != 0 ] && [ ! -s "$t/path" ] && grep -q 'not a lowercase SHA-256' "$t/out" || fail "the pin '$bad' was taken, or refused for another reason"
done

# A download that fails installs nothing.
FAKE_FAIL=1 run "$good"
[ "$status" != 0 ] && [ ! -s "$t/path" ] && ! unpacked || fail "a failed download installed something"

# A version that is not a release's (a path, say) is refused before anything is asked for.
: > "$t/asked"
status=0
PATH="$t/bin:$PATH" FAKE_ASKED="$t/asked" FAKE_ARCHIVE="$t/release.zip" RUNNER_TEMP="$t/tmp" GITHUB_PATH="$t/path" \
  TOFU_VERSION='1.2.3/../x' TOFU_SHA256="$good" bash "$here/install-tofu.sh" > "$t/out" 2>&1 || status=$?
[ "$status" != 0 ] && [ ! -s "$t/asked" ] || fail "a version that is not a release's was taken"

echo "install-tofu: ok"
