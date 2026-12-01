#!/bin/sh
# One launcher for the rerun and then the noise experiment, so the two never overlap.
# The rerun writes its own status; startup refusals land in launcher.out.
sh /root/cycles-switches-2/run-all.sh >/root/cycles-switches-2/launcher.out 2>&1 </dev/null
printf 'rerun launcher exited %s at %s\n' "$?" "$(date -u +%Y-%m-%dT%H:%M:%SZ)" >>/root/cycles-switches-2/launcher.out
sh /root/cycles-switches/noise/run-noise.sh >/root/cycles-switches/noise/launch.out 2>&1 </dev/null
