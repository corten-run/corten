#!/bin/sh
# Start the rerun alone once the chained noise experiment (and its launcher) has exited.
# The first launch faulted before preparing anything; its files are kept in aborted-1/.
while kill -0 "$1" 2>/dev/null; do sleep 30; done
printf 'noise chain exited; rerun launcher starting at %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" >/root/cycles-switches-2/launcher.out
sh /root/cycles-switches-2/run-all.sh >>/root/cycles-switches-2/launcher.out 2>&1 </dev/null
printf 'rerun launcher exited %s at %s\n' "$?" "$(date -u +%Y-%m-%dT%H:%M:%SZ)" >>/root/cycles-switches-2/launcher.out
