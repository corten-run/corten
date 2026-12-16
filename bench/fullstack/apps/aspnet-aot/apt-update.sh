#!/bin/sh
set -eu

log=$(mktemp)
trap 'rm -f -- "$log"' EXIT

update() {
    status=0
    LC_ALL=C timeout -k 5s 90s apt-get -o Acquire::Retries=5 update -qq --error-on=any >"$log" 2>&1 || status=$?
    cat "$log" || return 125
    return "$status"
}

if update; then exit 0; else status=$?; fi
# APT has no separate exit code for a mirror size mismatch. Match its exact English
# diagnostic, and do not retry any signing error, other APT error, or timeout.
if [ "$status" -ne 100 ] || ! awk '
    /^E: Failed to fetch https?:\/\/[^[:space:]]+[[:space:]]+File has unexpected size \([0-9]+ != [0-9]+\)\. Mirror sync in progress\?/ { mismatch++; next }
    /^E: Some index files failed to download\. They have been ignored, or old ones used instead\.$/ { summary++; next }
    /^[EWN]: / { other++ }
    END { exit !(mismatch && summary == 1 && !other) }
' "$log"; then
    exit "$status"
fi

echo 'APT index size disagreed with its signed metadata; retrying the strict update once' >&2
update
