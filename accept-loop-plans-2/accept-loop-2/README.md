# Accept-loop placement plan 2, per-core workers

The second placement plan for [#3461 Wait for shutdown once in each accept loop, and poll it only when it wakes](https://github.com/corten-run/corten/pull/3461),
taken at its fixed head `da83629d95` after the review found that a server moved to another task kept
the first task's waker. It was declared before any of its turns. Its companion,
`../accept-loop-2-default/`, reads the default runtime's accept loop on a host of its own.

- `plan.json`: plan 2, the `turnover` workload (`multiworker`, `GET /unstaged` with
  `Connection: close` on two per-core workers, each accepting from a socket of its own),
  `ordinary-shuffled`, R = 4, three-second turns of `wrk -t2 -c64`, on one c-16 host, capped at 2.0
  hours. It reads the margin only (+2% in user plus kernel cycles a request). No reduction is claimed.
- `retry.json`: the same plan with `retry: true` (K = 80), run only when the first run is complete
  and its A/A reads `not resolved`.
- `probe/`: the kit's `turnover` probe, unchanged.

The counted kit's whole record for the fixed head (`da83629d95` against `2f2f139a92`, both parts, read
from a description that declares the request path measured) is in `../kit-record/`. 29 of its 30
connection-turnover cases count 1,177 to 1,286 instructions a connection fewer; the 30th,
`abandoned-upload-cap-own`, whose count is the connection task's alone, reads +13.

Why no reduction: the first plan's reading (`evidence/accept-loop-run`) did not establish 1%, and
the kit's saving is estimated at under 2.5% of a connection's user plus kernel cycles, most of which
are the kernel's work to open and close it.