# Request Cost, counted, for timer-perwait

The counted kit (`bench/request-cost`) run locally as the hosted job runs it, for the pull request
"File a per-core worker's waits by timer step" at `7e85717354` against `main` at `2f2f139a92`: in
the kit's image on a local Linux machine (AMD Ryzen 9 9955HX), on a merge of the head into `main`,
`job.sh build`, `job.sh read` and `compare.mjs` (part 1), then the report-only `syscalls.mjs` and
`bytes.mjs` (part 2). No case of the kit waits with `corten::time` or runs a per-core worker, so
this is a control on the rest of the request path, not a reading of the change.

| File | What it is |
| --- | --- |
| `table.md` | `compare.mjs`'s output. It reads **does not pass as counted** on one case: `connect-tunnel`, 20,819 instructions a request against base's 20,502 (+317, over the budget of 102), head's three windows being 21,224, 20,819 and 20,527. Every other instruction row is within 21 of base's, no allocation row differs and the idle-memory medians are equal. |
| `repeat-connect-tunnel.txt` | That case counted again straight after the read, five alternations of `count.mjs --cases connect-tunnel` on the same two probes: base's medians 20,502 to 20,510, head's 20,501 to 20,511. Not part of the kit's reading. |
| `syscalls.md`, `bytes.md` | Part 2, report only: 3 system calls a request for `get`, `post` and `get-10-own` on both sides; requested and usable bytes a request equal in all eight cases. |
| `answers/` | `diff -a` of each answer the two builds give differently (eight page cases): the shell's build id (`corten-shell`), in a compressed body for the two browser cases. |
| `build.log`, `read.log`, `status`, `host.txt`, `description.md`, `container.log` | The kit's logs, each step's exit status (`compare 1` is the reading above), the tools' versions, the description `compare.mjs` read, and the second container's one line. The scratch directory's path is written `$S`. |
| `scripts/` | What ran it: `rc-outer.sh` (the containers), `rc-inner.sh` (part 1), `rc-repeat.sh` (the repeat). |