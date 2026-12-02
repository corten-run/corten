#!/bin/sh
# Waits for the rerun's launcher (after-noise.sh, which runs run-all.sh) to exit, then completes
# the noise experiment; run-noise-b.sh itself refuses unless the rerun's last status line is
# ALL-ENDED and no placement process is left.
out=/root/cycles-switches/noise/launch-b.out
log() { printf '%s %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$*" >>"$out"; }
case $1 in ''|*[!0-9]*) log "refused: not a process id: $1"; exit 2;; esac
tr '\0' ' ' <"/proc/$1/cmdline" 2>/dev/null | grep -q '^sh /root/cycles-switches-2/after-noise\.sh ' || {
    log "refused: process $1 is not the rerun launcher"; exit 2; }
log "waiting for rerun launcher $1"
while [ -d "/proc/$1" ]; do sleep 30; done
log "rerun launcher exited; rerun status: $(tail -n 1 /root/cycles-switches-2/log/status 2>/dev/null)"
sh /root/cycles-switches/noise/run-noise-b.sh >>"$out" 2>&1 </dev/null
rc=$?
log "continuation exited $rc"
exit "$rc"
