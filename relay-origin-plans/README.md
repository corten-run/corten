# Placement plan for a relay that says `unchecked_origin`

The cycle reading of [#3797 Let a relay leave the cross-site write check to the server behind it](https://github.com/corten-run/corten/pull/3797),
declared before any of its turns. Base `main` at `2a94566064`, the merge base; head `7be9cb3112`.

One plan (`"plan": 2`) of one workload, `relayleft`, run alone on a fresh dedicated-CPU cloud host
(16 vCPUs, Debian 13): `GET /left/account/orders` with a cookie, to a relay that says the word on the
head and is the same relay without it on the base. It is counted at +5.5%, over the budget (kind 6).
Class `ordinary-shuffled` (K 53), seed 2026122731, four recorded pairs after one that is not,
three-second turns of `wrk -t2 -c64`, with its own two-direction same-run A/A. The margin alone is
read: +2% in user plus kernel cycles a request. No reduction is claimed. No CPU model is asked for;
the one drawn is recorded and posted with the host's IDs on the pull request before its first turn.

**Retry.** `relayleft.retry.json` is the same plan with `retry: true` (K 80). It runs only when the
first run is complete and its A/A reads `not resolved`, at once, on the same host and boot, admitted
by `--retry-from` that run's results. Both reports are kept.

**Probe.** `probe/` serves the relay; its `build.rs` gives the route the word where the side's Corten
has it. The handler asks no other server: it answers with the cookie it was given to pass on.

**Before this declaration**, on a build host, the probe was built for base and head, with six
placements a comparison, which each answered as its unpadded binary; and the unpadded binaries of
base and head answered the request, to see whether they are alike. No load was run on these commits
and nothing was counted.
