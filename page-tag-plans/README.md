# Placement plans for folding a long page before its tag's hash reads it

The cycle readings [#3587 Fold a long page before its tag's hash reads it](https://github.com/corten-run/corten/pull/3587)
declares and merged without, by mistake. They are taken after the merge and before the release that has the change.
Base `42292a84c1`, the merge's first parent; head `24694bf9e6`, the merge.

Three plans (`"plan": 2`), one workload each, each run alone on a fresh dedicated-CPU cloud host (16 vCPUs, Debian 13).
Four recorded pairs after one that is not, three-second turns of `wrk -t2 -c64`, each with its own two-direction
same-run A/A. The margin is +2% in user plus kernel cycles a request. No CPU model is asked for; the one drawn is
recorded and posted with the host's IDs on the pull request before the host's first turn.

| Plan | Request | Class | Seed | Why it is read |
| --- | --- | --- | --- | --- |
| `page` | `GET /same`, a browser's headers | `ordinary-shuffled` | 2026123101 | a page of about 11 KB, tagged and compressed on both sides: it reads the larger key |
| `revalidated` | `GET /same`, a browser's headers and `If-None-Match: *`, answered 304 | `ordinary-shuffled` | 2026123102 | the same page, tagged and not compressed: the tag is the largest share it can be |
| `text` | `GET /short`, a browser's headers | `ordinary-shuffled` | 2026123103 | a tagged body too short to fold: it pays for the choice and saves nothing |

**Retry.** `<plan>.retry.json` is the same plan with `retry: true`. It runs only when the first run is complete and its
A/A reads `not resolved`, at once, on the same host and boot, admitted by `--retry-from` that run's results. Both
reports are kept.

**A miss.** If a bound does not meet the margin, the change is not accepted by this reading, the next release waits, and
the maintainer decides.

**Probe.** `probe/` is, byte for byte, the probe of
[the page-repeat plans](https://github.com/corten-run/corten/tree/evidence/page-repeat-plans/page-repeat-plans); it names
nothing the change adds. Its documents are the app's own bytes, not a page of `req.page`: a page carries a key made from
the executable, which differs in every link, and once it is compressed the kit cannot set it aside. They meet the same
tag stage and the same compression as a page. The `ETag` is masked: its hash is keyed anew in each process.
