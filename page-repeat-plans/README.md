# Placement plans for sending an answer again with the bytes it was compressed to

The cycle readings of the pull request from `perf/page-repeat`, declared before their turns. Base `main` at
`fed3278bad`, the merge base; head `26bd4f91eb`.

Four plans (`"plan": 2`), one workload each, each run alone on a fresh dedicated-CPU cloud host (16 vCPUs, Debian 13).
Four recorded pairs after one that is not, three-second turns of `wrk -t2 -c64`, each with its own two-direction
same-run A/A. The margin is +2% in user plus kernel cycles a request. `same` also reads a reduction, of at least 10%.
No CPU model is asked for; the one drawn is recorded and posted with the host's IDs on the pull request before the host's
first turn.

| Plan | Request | Class | Seed | Why it is read |
| --- | --- | --- | --- | --- |
| `same` | `GET /same`, a browser's headers | `ordinary-shuffled`, K 53 | 2026123001 | a page sent again: the bytes held are sent in place of a compression |
| `twice` | `GET /twice`, a browser's headers | `ordinary-shuffled`, K 53 | 2026123002 | what the change costs where it saves nothing: half the pages are new, and half are copied to be held and never asked for again |
| `revalidated` | `GET /same`, a browser's headers and `If-None-Match: *`, answered 304 | `ordinary-shuffled`, K 53 | 2026123003 | a page the browser has: tagged, and not compressed on either side |
| `short` | `GET /short` | `ordinary-shuffled`, K 53 | 2026123004 | every other request: it reads the app's shared settings, which are one field larger |

**Retry.** `<plan>.retry.json` is the same plan with `retry: true` (K 80). It runs only when the first run is complete
and its A/A reads `not resolved`, at once, on the same host and boot, admitted by `--retry-from` that run's results.
Both reports are kept.

**Probe.** `probe/` names nothing the change adds, so both commits build it. Its documents are the app's own bytes, not a
page of `req.page`: a page carries a key made from the executable, which differs in every link, and once it is compressed
the kit cannot set it aside. They meet the same tag stage and the same compression as a page. The `ETag` is masked: its
hash is keyed anew in each process.
