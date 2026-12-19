# `reset-own` under callgrind: base `076bcf5b5a` against head `83490bc0e1` (#3488)

What the Request Cost kit counts for `reset-own`, three runs a build, with every run's counted-window
dumps kept (`--separate-threads=yes --compress-strings=no --compress-pos=no`, as the kit writes them):

- `builds/`: the two commits and their probe builds' SHA-256, from the kit's own build step
  (`kit-in.sh` runs `bench/request-cost/job.sh build` on the pull request's merge with `main`).
- `cg/<base|head>/run-<n>/callgrind.2-<thread>`: the counted window (1,000 connections) of each
  run, one file a thread. `cg/*/count.txt` is the kit's count of those same runs.
  `cg-in.sh` ran them: `count.mjs` with its scratch kept, probe held to one CPU.
- `cgdiff.py` and its output `cgdiff.md`: self and inclusive instructions a request, a function's
  median over the three runs, summed over threads; the largest differences, and every function the
  change touches (none ran in either build's window).
- `repeats.txt`: three alternated rounds (`repeat-in.sh`) of the kit's ordinary count of the case.

The probe binary's path in each dump is shown as `/kit/...`; nothing else is changed.