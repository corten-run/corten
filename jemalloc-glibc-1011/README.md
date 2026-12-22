# card-market's image under jemalloc's settings and under glibc's allocator

The declared run for [#1011 Design Choice 23's jemalloc default rests on one flood run each and CPU rounds on a shared desktop; brotli and glibc's own tunables were never measured](https://github.com/corten-run/corten/issues/1011).
The plan was written before any turn: https://github.com/corten-run/corten/issues/1011#issuecomment-7952843491

- `setup.sh <commit>` prepares a fresh Ubuntu 24.04 c-16 and builds the image (here `928ec03291fb177c41103ba9617edd229735cccc`).
- `sizes.py` makes the longer pages' fixtures, `pair.sh` runs one comparison, and `run.sh` is the whole run, once, in the plan's order.
- `logs/` holds every log as the host wrote it, with `host.txt` (kernel, CPU, versions, image settings) and the start and end times.
- `python3 pairs3.py <log> glibc image 1 --swapped` reads a comparison (`glibc glibcb` for the `aa-` logs). The first pair is not recorded. The swapped bound is glibc's change against the image's.

A lower bound in Choice 23's table is the swapped bound `x` turned round: `1/(1+x) - 1`.
