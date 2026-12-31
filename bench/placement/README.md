# Placement run kit

These scripts run a workload **across placements**. [Pull requests, item 2](../../CONTRIBUTING.md#pull-requests)
defines the procedure; [design Choice 72](../../docs/design.md#choice-placement-runs) explains
why and records the spreads. This page gives the commands and the checks each script makes.
If the kit differs from the procedure, the kit is wrong.

A pull request's author writes one plan file, declares it as item 2 says, and runs the commands
below on a quiet Linux host. Nothing here is part of the workspace or of `corten`; it needs a POSIX
shell and its tools, GNU coreutils (`env -i`, `timeout`, `sha256sum -c`, `stat -c` and a `sleep`
that takes fractions of a second), `taskset`, `gzip`, `tar`, Node (standard library only), `git`,
`perf`, `wrk`, `curl`, a C compiler with binutils, and the Rust toolchain the plan names, whose LLD
makes every link. [What is this host's alone](#what-is-this-hosts-alone) lists what the scripts
assume beyond that.

## The plan file

One JSON file. `node plan.mjs <plan.json>` checks it and prints what it declares, the lines a pull
request's plan lists: K, R, the rank of the bound, both pad lists with their phases, the seed, and
the SHA-256 of the list of files the plan names by path. [`example/plan.json`](example/plan.json)
is a plan of `main` against itself, with the probe in [`example/probe`](example/probe). A field
that is not in this table is refused, so a misspelled field is not read as one left out.

| Field | What it is |
| --- | --- |
| `plan` | `2` for a new plan, whose every K is a fixed PR class. `1` is a plan declared before the [shuffled classes](#link-order), which keeps the class it declared and replays as it did, or a standing or trend plan. A plan 1 that declares a fixed PR class is refused by `plan.mjs` and on replay where its base's kit already has plan 2 (the base's `plan.mjs` defines `PLAN_VERSIONS`) or the checkout cannot read the base. A new pull request's plan written as plan 1 with `"pilot"` or a number reads at the trend's +1% margin and is not a counted pull request reading. |
| `name` | The run's name: lowercase letters, digits and hyphens. |
| `base`, `head` | The two commits the plan reads, each a full 40-digit id. A plan without them is not declared, and `plan.mjs` refuses it. |
| `probe.dir` | The probe's crate, a path from the plan file. Its binary is named `probe`, and its `Cargo.toml` takes Corten from `../work/crates/corten`: `build.sh` puts each side's tree at `../work`, and each side's `Cargo.lock` in the crate's copy, so the directory holds none of its own. It holds no symbolic link and is not one: `plan.mjs` refuses a link, since what it points at lies outside what the plan names. |
| `probe.tree` | The paths of the repository a side is built from (`git archive` of them at its commit); `Cargo.lock` must be among them. |
| `probe.toolchain` | The Rust toolchain, as `rustup` names it. |
| `probe.env` | The build's environment, names to text. The build sees these, `PATH`, `HOME`, where `rustup` and `cargo` keep their files, the toolchain and the kit's own three variables, and nothing else of the shell `build.sh` is run from. |
| `probe.build` | The build command, run in the probe's copy. |
| `probe.binary` | The built binary under the target directory, as `release/probe`. |
| `probe.start` | The command that serves `$BIN` on `127.0.0.1:$PORT`: the allocator, its settings and the probe's configuration belong here, since a server sees `PATH`, `HOME`, `PORT` and `BIN` and nothing else of the shell `run.sh` is run from. It must be, or `exec`, the process that listens: the kit stops the process the command is and nothing it started, so a command that starts the server and waits (a shell that does not `exec` it, say) can end on TERM and leave the server listening, and `verify.sh` fails when anything still accepts on its port after a stop. A workload may give a `start` of its own. |
| `host.split` | `true` for a split plan, otherwise absent. The individual assignments go in the posted plan. |
| `host.cpuModel` | For a split plan, the exact CPU model all hosts must have, as `sh run.sh --host-id` prints it after `model `. Otherwise, text the host's CPU model must contain, or `null` for any. |
| `host.cpus` | `server`, `load` (a list) and `driver`: CPUs of their own for the server, `wrk`, and the driver with `perf`. |
| `load` | `threads` and `connections` of `wrk`, and a turn's `seconds`. |
| `R` | Recorded pairs per placement, after one that is not. |
| `placementSeconds` | The time limit of one placement; past it the placement is stopped and has failed. |
| `pilot` | Optional: `K` of the pilot A/A, and `why` when it is not 100. |
| `workloads[].name` | Lowercase letters. A work directory runs one workload. |
| `workloads[].secondCpu` | Optional second server CPU, distinct from `host.cpus.server`, both load CPUs and the driver. Selects the [two-worker checks](#two-workers); required for `multiworker`. |
| `workloads[].declared` | What the plan says of the workload; the report prints it. |
| `workloads[].request` | `path`, `headers` (each `"Name: value"`) and optionally `method` (default `GET`), `body` (UTF-8 text, absent by default), `chunked` (positive chunk sizes in bytes, with a body), `batch` (identical requests per write, 1 to 256, default 1), and `next` (a GET written after each of them on the same connection, `{ "path", "headers" }` alone, so a write is `batch` pairs). The path starts with `/`, is printable ASCII and holds no quote, backslash or `#`. It is sent as written, including `/./` or `/../`. Opaque `script` entries are refused. |
| `workloads[].status` | The status every compared answer must have. For a timed 4xx or 5xx, also set `request.countStatus` to the same integer. The load client then checks each response's status, not just its total number of HTTP errors. A different status, incomplete accounting or transport error still refuses the turn. This adds work on the load client, not the measured server. Compare builds within the same workload; do not infer identical load throughput to the default GET. |
| `workloads[].mask` | The header values masked when two answers are compared: `{ "header": name }`, with `"range": [low, high]` for one the workload's cost depends on. `[]` when none. Every masked header must differ between two starts of the base, and one with a range (`low` under `high`) must also be within it in every answer; a single stated value could not do both, so the kit takes a range alone. A header with a range that the two starts send alike stops the run at `verify.sh`: see [what it does not do](#what-it-does-not-do), item 12. |
| `workloads[].K` | In a new plan, a [shuffled class](#link-order), or `"brotli"`; a class of pads alone only where a side has code aligned beyond 16 bytes. For a previously declared plan or standing trend (plan 1), `"pilot"` (the smallest K the sizing check passes from this plan's pilot) or a number from 5 to 254. |
| `workloads[].retry` | Optional, `true` only with a fixed PR class. The predeclared fallback uses 1.5 times the class K, rounded up. See [Fixed PR classes](#fixed-pr-classes). |
| `workloads[].sizedFrom` | With a number for K, and only then: which eligible A/A the number was sized from, in words a reader can follow to it (where it is kept, its run, its comparison). The declaration and the report print it. |
| `workloads[].seed` | The seed of the order its placements run in. |
| `workloads[].reads` | The thresholds this run reads across placements: `["margin"]`, `["reduction"]` or both. In a pull request's comparison, one a single build already read outside its band is left out and stays as that build read it, but for the margin of a workload read for the catalog's `page` or `json`: see [what it does not do](#what-it-does-not-do), item 14. The former requirement for making `App::own_http1` the default asked for the margin on every workload, with the reduction too on one read for a CPU-cost win; no single build would decide it. The maintainer waived that reading, not the kit's checks ([design Choice 78](../../docs/design.md#choice-own-http1)). |
| `workloads[].reduction` | The smallest worthwhile reduction as a fraction (`0.02`), or `null` when the plan declares no benefit side. |
| `workloads[].recordsSpread` | Whether the plan declares, before the run, that its A/A records a placement spread. Must be `false` with `balancedPhase`. |
| `workloads[].balancedPhase` | Optional, `true` or absent. Read this workload in [balanced-phase blocks](#balanced-phase-blocks); K, including the pilot's K, counts blocks for this workload alone. |
| `workloads[].phaseFrom` | The qualifying ordinary pilot record's SHA-256, lowercase hex. Required for a non-dry balanced-phase part; not used by ordinary workloads. |
| `workloads[].expect` | Optional: the exact contents of `answers/diff.txt` when base and head differ by design. This is the system `diff` of the masked headers (empty when identical), then one line: `bodies differ: <A> and <B> bytes, sha256 <A's> and <B's>` or `bodies same: <N> bytes, sha256 <its>`, with each SHA-256 in full. The check compares these files byte for byte, binding the header changes and both bodies. A `bodies same` line requires a header difference. Without `expect` the answers must match and `diff.txt` is empty. The kit creates that file once, refusing anything already at its path, and preserves header bytes that are not UTF-8. |

With no method, body, chunk sizes or batch specified, the single GET still uses curl for its
answer check. Timed turns use [`get.lua`](get.lua) unless the plan counts an exact refusal
with [`refusal.lua`](refusal.lua). To time a 304, set `status` and `request.countStatus` both to
304, declare `request.method: "GET"` and `If-None-Match` or `If-Modified-Since`, and omit the request body.
[`not-modified.lua`](not-modified.lua) then counts each 304 and refuses a different status or
incomplete accounting. Historical uncounted 304 plans are readable with `--legacy`, but do not
establish the status of each timed reply. To read a POST, for
example, declare `{"path":"/post","headers":["Content-Type: text/plain"],"method":"POST","body":"ok"}`.
To send it with `Transfer-Encoding: chunked` instead of `Content-Length`, add `"chunked":[1,1]`.
The list must be nonempty and add up to the UTF-8 byte length of `body`. The kit prefixes each
chunk with its hexadecimal size and ends the body with a zero chunk, with no extensions or
trailers. To read 16 requests written together, use `"batch":16`. To read a connection whose
requests alternate between two kinds, a planned read followed by a request to another route, say,
add `"next":{"path":"/page","headers":[]}`: each request is followed by that GET, whose path and
headers follow the same rules, and a write of `batch` pairs gets twice `batch` replies, each with
the workload's status. A request is then one of either kind, and the cycles a request are those of
the pair halved. With any of these options set,
[`request.mjs`](request.mjs) builds the HTTP/1.1 bytes both the generated `request.lua` and
the answer check send. The plan can provide one `Host`; otherwise it is `127.0.0.1:<port>`.
This mode takes no plan-supplied framing or connection headers and does not support HEAD or
CONNECT. A batch is at most 1 MiB on send, including framing. With `countStatus`, omit
`batch` or set it to 1: if a server closes after the first refusal in a pipeline, `wrk`
can reconnect without counting the unanswered requests as failures.

For each capture, the checker makes one loopback connection, writes the complete batch at once
and reads all its replies in order. It uses the request-cost kit's length-framed reader: each
reply normally must be a final HTTP/1.0 or HTTP/1.1 response with one `Content-Length` and a status
that allows content. An exact 304 is the exception: one reply ends at its headers (at most 64 KiB)
and the comparison seals two empty bodies. A 304 can carry a representation length in HTTP, but
this workload refuses a nonzero length or transfer coding because `wrk` can wait for content that
won't arrive. Declarative plans still do not support 1xx, 204 or 205, or chunked and close-delimited
responses. Each wire reply has one header block with CRLF line endings. A bare LF
cannot end the block early for the mask or shell key check, at capture or on replay.
The one-reply 304 capture rejects surplus bytes already received with the headers. It closes
at the message boundary and does not assert that a kept connection would never send later bytes.
For an exact 304, replay verifies the three captured header blocks against the comparison's
seal and re-derives the counted CSV from the raw turns.
The whole batch has 10 seconds and a 16 MiB receive limit. Every reply must have the plan's
status; comparison and the mask checks run at each reply position. For a batch, the kept
response files are numbered in order. The header diff labels each block `reply N:` and
the body lengths and digests in `diff.txt` and `bodies.txt` describe the ordered body bytes
with each body prefixed by its decimal length and a newline. This keeps even a difference
only in the order or boundaries from passing. The handoff additionally seals the generated
script's digest and reply count; replay requires that proof for both unpadded verification
and the placement comparisons. For new runs, replay also checks the original
ordered headers and raw bodies from both starts. Each start's manifest pairs each header
block with its raw body's SHA-256. The manifest digests are in `verify/starts.txt` and
`verify.log`. At each reply position the masked values must differ and the raw bodies must
match across starts. Different positions may have different bodies. Use the original kit
for older batches with header-only manifests. For earlier default GET results, `report.mjs --legacy`
uses their saved verdicts; this does not re-prove their two-start mask check.

Replay on a copy to preserve the original report. An archived run that used an opaque Lua script can still be
inspected with its original kit, but this kit will not report it as qualified answer parity.
The new check does not establish that an earlier POST or pipeline run answered the measured
request as intended.

The kit writes the workload's header mask to `plan/mask.json`. An older plan may also contain
`mask.sed`; the current kit does not read it. Leave saved plans and their evidence unchanged.

<a id="shell-key"></a>**The shell key.** Corten hashes the running executable into a page's
`corten-shell` key. Even relinking the same code with a pad changes it. The value is build
identity, not a change in the work of serving the request: the same code writes the same
number of bytes. A plan cannot mask it. Each final header block the kit reads, including
at startup and on replay, may have at most one `corten-shell` field. Its value, K, must
be exactly 16 lowercase hexadecimal digits. A final block with this field cannot have
folded lines (a continuation beginning with space or tab). The kit refuses the reserved 16-byte marker
`{corten-shell-1}` anywhere in the raw final block or body, even without a key. This way
a literal value cannot pass for a replaced key. When the two executable SHA-256s
differ, the kit substitutes that marker for K in the field and in every
exact occurrence of `<meta name="corten-shell" content="K">` in that answer's body.
Without the header it changes no body bytes. A tag with any other value or spelling,
the key elsewhere, interim headers and trailers stay as received.

Both answers get the same treatment. Every other body byte still counts, so moving,
adding or dropping a tag on one side fails the padded check or shows up in the difference
between commits. The kit need not decide whether either answer is well-formed HTML.

Equal binary digests mean raw keys and raw bodies, even on different ports. The same
applies without digest evidence. A difference stays raw in `diff.txt`. After two copies
of one binary answer alike, `bodies.txt` uses the marker for the separate check against
other placements: even when base and head are identical, the pads differ.

Raw captures stay intact. At capture, A and A-again must agree after masking the
headers and have identical raw bodies and the same original key. V2 seals the
raw header and body SHA-256s of A, A-again and B at each reply position. Replay
checks each capture against its own seal, so even a masked header cannot change
after capture. It compares A's masked headers again, checks that A repeats its
raw body and key and that each batch keeps one key. B need not equal A: replay
checks the masked headers and comparison bodies against the verdict, including
the header edits and full body digests of an expected difference. For a 304
the handoff seals all three header dumps and the two A keys (the digest of
empty bytes for an absent key); all three
saved body files must exist and be empty. Even without a plan, standalone
verification requires the same final status for every reply of A, A-again and B.

**Threat model.** Replay checks for accidental corruption, tool defects and
mixed or stale evidence. It does not defend against someone deliberately
rewriting digests consistently across files: that person could also rewrite
`report.json`.

Default replay requires a `sealed-v2-` run ID and gives
the v2 guarantees below. It never guesses the format from other files.
Verification and placement handoffs require a repeat proof, as do trend
prechecks and standalone verification. V2 checks the run ID (one final LF)
and its records, rejects duplicate binary names, and requires v2 references
for sizing, phase admission and retry. V2 replay applies the same plan checks as
a fresh run, including `countStatus: 304` for a timed 304. Fresh plans and v2 text records require
UTF-8 without a leading BOM or NUL bytes and unique JSON keys. Verification
and confirmation records must be complete, unique and newline-terminated.
The verification count must match the planned binaries, and each binary's
confirmation must match its own verified handoff.
The host identity must have unique keys and one nonempty CPU model matching
the plan. The dry-run markers in any retained `host.txt`, `built-for.txt`,
`plan/resolved.sh` and run reports must agree with `DRYRUN` and the resolved plan.
The saved reports and shell settings must agree with the plan on K and
whether the kit checked it. A dry run cannot size another run or give a
standalone sizing recommendation.

For runs made before v2 (bare IDs and `sealed-v1-`), **the operator must
explicitly choose** `node report.mjs --legacy <results dir>` or
`node report.mjs --legacy --recompute-digest <results dir>`. The same
option is `{ legacy: true }` for programmatic replay. This choice is visible
on stderr, not in the report or digest. It gives only
[main's checks at fe86a7594f](https://github.com/corten-run/corten/commit/fe86a7594ff4608433e8be10a6b515c72d15d45e),
gaps included. A v1 GET seal covers headers alone. Legacy replay does not
prove raw repeat equality or scan for evidence of a rewritten run ID.
It refuses a v2 ID, but cannot authenticate a relabelled directory. Check
the archive SHA-256 in the evidence tag: it binds the published run.
Fresh plans never accept legacy sources, even with explicit opt-in.

Both starts of one binary must keep the same key or both omit it, and repeat the
raw body at each position, even without a mask. For an ordinary GET the start seal
hashes the two SHA-256s in order, headers then body. The report rechecks both starts
for every `sealed-v2-` workload. At capture and on v2 replay, both GET starts and all
three answers in each GET handoff need one complete HTTP/1.0 or HTTP/1.1 final response of
the planned status. Each block, interim or final, can use either version and must
end in its own CRLF blank line. A status line can end at the three digits or
have a space followed by an optional reason phrase. A GET's 101 ends the HTTP
blocks. For compatibility with real upgrades the kit accepts one
`Content-Length: 0` on a GET 101, never a nonzero length or transfer coding.
That zero does not frame the switched bytes. Other 1xx responses must be
followed by another complete block.
Folded fields, conflicting framing and duplicate lengths refuse the answer.
Ordinary GETs may be close-delimited. Only HTTP/1.1 permits chunked responses,
and only a chunked GET may have trailer fields after the block. Curl saves its body
decoded; where a length is given it must match the saved bytes. A 204 has no
body or framing. An ordinary GET's 304 has no body, but may describe the
representation's length or, in HTTP/1.1, its chunked transfer coding.
The stricter framing rule above applies to exact 304s.
Both exact 304 starts must have empty bodies and pass the capture checks.
Every v2 handoff requires both the raw headers and the body file for every
reply of A, A-again and B, even when the body is empty.

The same comparison applies to the unpadded check, verification of every pad, pilots,
A/As and changes.

The pad lists are not in the plan: `pads.mjs` gives the two lists for a K in the declared mode,
and `plan.mjs` refuses lists that miss that mode's phase rules.

The bodies line took its SHA-256s, and a difference in the headers alone its `bodies same` line, in
[#2152 A plan's expected difference holds a placement to its bodies' lengths, not to the bodies](https://github.com/corten-run/corten/issues/2152).
An expected difference written before then has the lengths alone, or no bodies line when the
bodies were the same, and `plan.mjs` now refuses both: record it again. Kept results are read as
the kit they ran under compared their answers, and their `kit-sha256.txt` names that kit's
files: results of an earlier kit were held to the bodies' lengths, or to no body when the headers
alone differed, not to the bodies.

## Two workers

For a change to a lock or shared atomic, include a two-worker reading on a request that reaches it,
**beside** the applicable controls. A change that changes only an existing atomic's type or
arithmetic, and keeps its operations, orderings, shared locations, call sites and counts per
request, with no operation moved to a path that runs more often, needs none
([CONTRIBUTING](../../CONTRIBUTING.md#pull-requests), item 2). [The multiworker
plan](multiworker/plan.json) uses the example's short, unstaged GET with 64 kept connections to one
shared [`App::per_core()`](../../docs/guide/app.md#one-event-loop-per-core). Its probe also serves
an API's planned JSON and text reads, through the stages, at `/api/json` and `/api/text`, and a
live stream of one fragment at `/live` (what a request does as it makes a stream), and takes
`1` after the port to serve one worker on one server CPU, and `router` after that to serve the
app's router alone on a `Server` (a stream under a server with a stop of its own asks for its
server as it is made; under `serve_on` none does). The example compares one commit to itself.
Set the base, head and CPU assignments before declaring a change. Adapt the probe and request if
these GETs miss the changed work. This GET is `ordinary` (no deliberate wait, pipelining or
compression); classify other work by what it does. [The turnover plan](turnover/plan.json) is that
adaptation for accepting: the same GET with `Connection: close`, so each request opens a connection,
served from the shared queue (`App::per_core`) on a side whose Corten lacks `App::per_core_sockets`
and with a socket for each worker on a side that has it (its probe's `build.rs` chooses). `wrk` does
not count connections, so the turnover is what the request asks for, not a count ([item
15](#what-it-does-not-do)).

From `bench/placement`, select it just like any other [gated part](#the-commands-in-order):

```sh
node plan.mjs multiworker/plan.json gated multiworker "$work"
```

Choose five distinct CPUs on separate cores. The two server workers share the affinity
mask of `host.cpus.server` and `secondCpu`; Linux can move either worker within that pair.
The two load CPUs and the driver are separate. The kit tries each CPU individually because
a combined mask can silently shrink. At readiness and after load it checks the process and
both `corten-core-` threads' actual masks in Linux `/proc`. The same two workers must each
accrue CPU time, but CPU time alone does not show that both served requests.

Each turn starts a fresh server. Only the measured GET increments a counter, one per
worker on separate cache lines. The counts start at zero. The driver reads them from
`/workers` before and after load, outside perf, and compares them with wrk's completed
requests. Use a single ordinary GET with status 200, not a batch. At most one request
per connection can still lack a counted reply. The kit refuses a shortfall or more than
64 extra requests. Even after subtracting **all** extras from each worker in turn, each
must account for at least 10% of completed requests. The 10% floor is a participation
safeguard, not a calibrated contention threshold: it allows an uneven split and refuses a
worker that served only a token share. Keep this accounting in both builds
when adapting the probe. It measures participation in one load window, not a lock wait
or simultaneous execution at a particular instant.

Each two-worker counts row includes the SHA-256 of the observations, labelled with the
placement, pair and side. The report checks their order, the placement's counts seal and
each worker's share again. An unavailable CPU, fallback to the calling runtime, missing
observation or insufficient share leaves no reading, never a zero.

The usual `perf stat -p` counts the server process, including its workers. Divide the totals
by completed requests once. Compare the change against its own two-direction
`aa-multiworker`, not a single-worker A/A. The [weekly trend](#the-trend) still runs only
`plain` and `unstaged`; it does not select this workload.

## Fixed PR classes

For a new measured PR, declare `"plan": 2` and use `"K": "ordinary-shuffled"`,
`"delay-shuffled"`, `"pipeline-shuffled"` ([Link order](#link-order)) or `"brotli"` as
[Choice 72](../../docs/design.md#choice-placement-runs) specifies. Use `"ordinary"`, `"delay"`
or `"pipeline"`, the classes of pads alone, only where a side has code aligned beyond 16 bytes:
for a plan 2, `build.sh` stops before any placement is linked, and `report.mjs` refuses the
results, when neither side's `record-<side>.json` has such code. A plan 1, declared before the
shuffled classes, keeps the class it declared, and its readings replay as before. Set `R` to 4 and use
three-second turns of `wrk -t2 -c64`. For one host set `host.cpuModel` to `null` and report
its recorded model. A split plan still records the assigned hosts and their common model.
Declare `"margin"` in `reads`, with `"reduction"` as well
when claiming a CPU-cost win. Set `recordsSpread` to `false` and omit `pilot`, `sizedFrom` and
`balancedPhase`. Run the `gated` part without `--sized-from` or `--phase-from`; there is no
separate pilot. The kit resolves the class's K, runs the change and its own two-direction A/A,
and holds all three upper bounds strictly below +2% in total cycles. It reports the equivalent
user-cycle percentage assuming kernel cycles are fixed. It prints the pilot's eligibility
statistics on the same-run A/A as diagnostics, not as a separate gate. A missing or unresolved
bound stays not passed. At most one retry is allowed. Declare the retry before the first plan's
first turn. Run it only when the first run is complete and its A/A reads `not resolved`; an
incomplete run goes to the maintainer. The retry plan differs only by `retry: true` on the
workload; its K is 1.5 times the class K, rounded up. Pass `--retry-from <first run results dir>`
to `plan.mjs` for a non-dry retry. It replays the first run, checks that the plan and inputs match,
and records the first report's SHA-256 in the resolved retry plan. Keep both reports; review
checks predeclaration and can verify the digest with `node report.mjs --recompute-digest <first run results dir>` (add `--legacy` for pre-v2 reports).
Declaring a class does not prove the workload belongs to it; review checks the actual work.
Previously declared plans and the standing trend keep their sizing and +1% A/A rules.

### Link order

`"ordinary-shuffled"`, `"pipeline-shuffled"` and `"delay-shuffled"` are the same classes read
across placements that differ in link order as well as in pad
([Choice 72](../../docs/design.md#choice-placement-runs) gives their K and why). Everything above
applies to them. A placement is then a pad and a link order: `build.sh` relinks it with the pad
first, as before, and every `.text.*` input section after it in the order LLD's
`--shuffle-sections=.text.*=<seed>` gives for that pad's link seed. The seed is derived from the
workload's `seed` and the pad's size (`links.mjs`), so base and head at one pad share a link
seed, the A/A's two sides never do, and a plan names every link it makes. A seed orders a side's
own list of `.text.*` sections: base and head get one order only when their lists match, and a
change that adds, removes or renames a section gives them unrelated orders. `plan.mjs` writes the
seeds to `plan/link-seeds.txt` and prints their SHA-256 in the declaration.

For each placement `build.sh` links it twice and refuses two links that differ, then checks it
with `layout.mjs --shuffled` against its side's unpadded binary and map: the same functions and
the pad, the pad first and nothing before its end, each function at its unpadded address modulo
16, or modulo its input section's alignment when that is less (LLD may place a section aligned to
1, 4 or 8 bytes at any multiple of its alignment), and at most half of the unpadded binary's
neighbours still next to each other in order. `verify.sh` then checks every placement's answers
against its unpadded binary, as for any class. `report.mjs` refuses a placement whose recorded
link seed is not its pad's or whose layout check was not the shuffled one. These classes take no
second pad: `build.sh` refuses (`REFUSED`, exit 3) a side with code aligned beyond 16 bytes,
which is read with a class of pads alone. A fixed class's report says which order it read,
"Link order: shuffled" or "Link order: pads alone" (a `--legacy` replay prints the page it
always did). Brotli has no shuffled class: no shuffled Brotli run has
been made to check one, and the K the model asks for it (113, 170 for a retry) would take
about 150 minutes of turns.

A shuffled class runs more placements, so a gated part takes longer. With the kit at
`eddf416f6a`, whose shuffled classes had K = 51 and 60, on c-16 hosts a `multiworker` part of
`ordinary-shuffled` took 82 to 86 minutes of turns and a `pipelined` part of
`pipeline-shuffled` took 95, each with 3 to 4.5 minutes to build and link and 4 to 5 to verify
(measured). The same `pipelined` part read with `pipeline` (K = 33) on the same host took 52
minutes of turns, 3 to build and 2.5 to verify. At this kit's K of 53 and 62, the same
per-placement times give about 85 to 89 and 98 minutes of turns (estimated).

## Balanced-phase blocks

An ordinary pilot must already be eligible but size no K on this setup, workload and R. Run
`node report.mjs --phase-diagnostic <ordinary pilot results dir>` on that complete pilot. The
report replays the ordinary pilot, checks its eligibility and that it sized no K through 254,
then holds out one placement at a time. It compares the squared errors of predicting its median
from the other medians in its ordered pad-phase pair or from all other medians regardless of phase.
The screen is positive when all 16 cells have at least three placements and the phase predictor
removes at least half the squared error. Chance or an execution effect that follows phase can
pass this descriptive screen. Only the new, predeclared balanced pilot measures spread under
this protocol. The diagnostic writes nothing; it prints the source record's SHA-256.

The check that no K sizes reuses the same seeded placement draws across candidate values of K.
Each K still groups those draws at its own width, with the same bounds and failure limit.
This speeds up the diagnostic, admission and explicit replay, not the measured workload.

With the maintainer's approval, add `"balancedPhase": true` and that SHA-256 as `phaseFrom`.
Supply `--phase-from <ordinary pilot results dir>` when resolving each non-dry balanced part.
The kit checks the declared digest against the source plan, inputs, run and host record, and
placement receipts and counter CSVs. It checks matching setup, workload and R, eligibility,
no K through 254 and a positive screen, and saves the admission with the result. To re-verify
it, use `node report.mjs <balanced results dir> --phase-from <ordinary pilot results dir>`.
For a pre-v2 diagnostic or replay, add `--legacy`; both parts must be pre-v2.
Without the source, replay labels the admission as recorded at resolution and not re-verified
(`phaseAdmission.reverified: false` in JSON). Trend does not run balanced blocks.
Cite the pilot, its sizing refusal and diagnostic, and the approval in the declaration before
the balanced pilot's first turn. Reviewers check approval, publication before that turn and no
prior binding miss. Neither a prior gated reading nor a binding single-build miss is changed.
An ordinary pilot cannot size blocks or vice versa; a dry run needs no admission evidence.

In both the change comparison and the A/A, side A uses p and side B uses q. The generator gives
A phases 0, 16, 32 and 48 per block. Within each block q - p mod 4096 takes one difference from
 each page quarter. In pad-list order, B rotates by one phase per block, each four-block rotation
covers all 16 ordered pairs, and each 64-block cycle uses all 256 aligned differences once before
any are reused. Pad sizes never repeat. The seed shuffles the blocks and their placements; the
four- and 64-block cycles do not describe prefixes in execution order. A gated run still turns
the change and A/A back to back at each placement. Neither the pads nor their order depend on their readings.

One observation is four placement pairs. For each repetition, average A's four per-request costs
and B's four per-request costs separately, then read B / A - 1, and A / B - 1 for the A/A with its
labels swapped. The median of the R changes is the block median. The existing eligibility checks,
sizing models and gate use the K block medians. `report.md` and `report.json` also report per-phase
costs and changes: within a block, match A and B with the same pad phase by repetition, then
summarize across complete blocks. A passing block verdict flags any same-phase cycle median at
or above +1% without changing the verdict. These phase figures and the placement rows are
diagnostics, not additional threshold readings or a single-placement spread. A failed placement makes its
block incomplete and leaves its comparison without a bound; the run still attempts the remaining
placements in the declared order and retries none. Build and verification failures stop the run
as before.

K is 5 to 254 blocks, up to 1,016 placements per comparison. At 77 seconds per placement in the
saved Brotli pilots, a pilot of 100 blocks would take about 8.6 hours; at 254 blocks a pilot would
take about 21.7 hours, and a gated part (change and A/A) about 43.5, before builds and verification.
Budget host time before the pilot and decline a sized run that will not fit rather than lowering K.
Use `pilot.mjs` and `--sized-from` for blocks: the older `size.mjs <comparison>` reader takes
individual placements and cannot size a balanced-phase run. A balanced gated run requires
`--sized-from` even when the plan gives a number for K.

The [first predeclared balanced-phase pilot](https://github.com/corten-run/corten/tree/evidence/placement-balanced-phase-2337-pilot/placement-balanced-phase-evidence#the-predeclared-balanced-phase-pilot)
read 100 complete blocks of `gzbr` on a Xeon Platinum 8168 at R = 8 and sized K = 16 blocks
for that setup. It was an A/A, not a gated run. [Choice 72](../../docs/design.md#choice-placement-runs)
records what the pilot showed and what remains untested.

## The commands, in order

Run the kit from a checkout of the repository that has both of the plan's commits (`git fetch`
them into a shallow clone): `build.sh` takes each side's tree from it. A part of a plan (`pilot`
or `gated`) for one workload runs in a work directory of its own, an absolute path without white
space outside the checkout.

1. `sh setup.sh <toolchain>` once on a fresh Debian 13 host, as root: the packages, the toolchain
   and the two kernel settings `perf` needs. On another system install the same tools by hand,
   `libzstd-dev` and `pkg-config` among them: the kit's plans link zstd to the system's `libzstd`
   (`ZSTD_SYS_USE_PKG_CONFIG=1`), and without it the build stops. Leaving that setting out is no way
   round: `zstd-sys` then compiles its own C, whose input sections of `.text` aligned to 32 and 64
   bytes (132 of them in a `multiworker` probe in December 2026) a shuffled class refuses.
2. `node plan.mjs <plan.json> <pilot|gated> <workload> <work dir>` writes `<work dir>/plan/`: the
   plan's bytes and SHA-256, the pad lists, the seeded order, the request, the mask, and
   `inputs.sha256`, the probe's files, the kit's request script and the expected answer, each
   with its SHA-256. The plan file's SHA-256 covers the declared paths and not what is
   at them, so the list's own SHA-256 is printed with the declaration and declared with it.
3. `sh build.sh <work dir>` checks its copy of the probe against that list, builds each side once,
   captures its final link, links every placement and makes every check that needs no running
   server. It ends with `BUILD-DONE`, or with `REFUSED:` and exit 3 when a side has no reading
   across placements.
4. `nohup sh run.sh <work dir> ><work dir>/run.out 2>&1 &` checks the host and the counters, has
   every placement answer as its unpadded binary (`verify.sh`), runs the placements in the seeded
   order (`turns.sh`) and writes the report. Leave the host alone until `run.out` ends with
   `ALL-DONE`; the line before it is `RUN-ENDED <outcome>: ...`.
5. `<work dir>/results/report.md` is the page for the pull request, `report.json` the same
   figures, and `results/` the evidence: the probe's source as built, the request script and each
   build's environment among it. An evidence tag keeps the reports, summaries and provenance; raw
   per-turn records go in an archive outside Git, recorded by its location and SHA-256, as
   [Benchmark results](../../CONTRIBUTING.md#benchmark-results) asks, and a file left out of both
   because a commit holds it (such as the probe's source) is listed with how to restore it.
   `node report.mjs <results dir>` prints the page again and writes `report.json` again, from the
   same files. For pre-v2 runs add `--legacy` and work on a copy. The checkout must be able to
   read the plan's base commit: a plan 1 with a fixed PR class whose base it cannot read is
   refused, and the fix is to fetch the plan's base commit, never to edit a plan whose digest
   the results record.
   An incomplete or refused replay never replaces an existing
   `report.json`: its run identity is evidence for the next read.

A part is run once. `run.sh` refuses a work directory that already holds results, and the rule's
"no placement is rerun, replaced or dropped for its result" goes further than a script can see:
that a part of a plan has not been run before, in another work directory or on another host, is
the author's to keep, and so is keeping every run's results, a failed run's included.

For a previously declared or standing plan in two parts, a pilot and then a gated run whose K
that pilot gives:

1. Run the `pilot` part as above. `node pilot.mjs <pilot work dir>/results` prints whether the A/A
   is eligible, the models kept and the smallest K that passes the sizing check. The scan takes
   minutes and prints each K it tries on standard error.
2. `node plan.mjs <plan.json> gated <workload> <work dir> --sized-from <pilot work dir>/results`
   takes that K, and refuses when the pilot ran under another plan file or on other files than
   the plan now names by path, is not eligible or sizes no K. Then `build.sh` and `run.sh` on the
   new work directory, on a host of the pilot's CPU model. Under the
   [machine-and-boot rules](../../CONTRIBUTING.md#workloads-on-separate-hosts), a split plan
   keeps a workload's pilot and gated part on its assigned machine and boot.

   A plan run on one machine posts no host assignment and may reboot between parts.
   If any part runs on another machine, whether for a split plan or for a gate run on another
   machine of the pilot's CPU model, post each machine's machine ID fingerprint and Linux
   boot ID before its first turn under the plan, including a dry-run turn. A part whose saved
   IDs do not match the posted IDs for its machine is not read.

With a number for K the plan's `sizedFrom` says which A/A it was sized from. When that A/A is
results of this kit, `--sized-from <results dir>` checks the number: the A/A must be eligible, K
must pass at that K itself, and the A/A's request, start command, load, mask, build command,
build's environment, probe and request script must be this plan's, or `plan.mjs` refuses (item 11
of [what it does not do](#what-it-does-not-do) lists what is not compared). V2 replay refuses
a `sized` record in `plan/resolved.json` unless it names a different run on the same CPU model
and gives the resolved K and a passing count at its rank for each kept model (smoothed alone,
or normal and smoothed). It cannot recompute the counts or model selection without the source
A/A. A reviewer checks them by running the same `node plan.mjs <plan.json>
gated <workload> <a new directory> --sized-from <the A/A's results>` and comparing the counts it
prints with the report's. Without `--sized-from` nothing checks the
number, as when it was sized from an earlier kit's A/A: `report.json` then has `"sized": null`,
and every reading on the page is followed by "K not checked by the kit", so the page never prints
a bare pass for a K the kit did not check. Showing that such a K meets the sizing rule is the
author's. `node size.mjs <results dir>/<comparison>` prints the chance that an A/A fails at each K
under each model for a complete v2 comparison. For older results use `size.mjs --legacy`
(the original CSV-only check) or `pilot.mjs --legacy` for a historical pilot report.

`DRYRUN=1 node plan.mjs ...` makes the work directory a dry run: 6 placements (6 blocks for a
balanced-phase workload), 2 pairs per placement and 1 s turns (`DRY_K`, `DRY_R`, `DRY_TURN`),
every check live, the report headed as read for nothing. Use
it to find a plan's mistakes before the run that counts. Its turns are still turns on padded
placements of the plan's commits: where the Choice ties a pull request's next plan to any further
such turn, stop after `build.sh`, which starts nothing.

A dry run checks that a supplied `--sized-from` names a sealed-v2 run, then ignores its sizing
result and takes K from `DRY_K`. It sizes nothing and checks no K, so it does not show that a
gated part binds to its pilot, that the K passes, or that `build.sh`, `run.sh` and `report.mjs`
take a part of that size. Resolving the gated part without `DRYRUN` shows the first two and
builds nothing. Only a run shows the third, and a part that is read is run once, so a fault met
there is not mended by running it again. The kit has gone down that path in a test read for
nothing and in all four trend runs, though the second sized a gated part only for `unstaged`
([Tests](#tests) says what each was and what no kept run has shown).

`sh selftest/selftest.sh <work dir>`, after `build.sh`, shows on that host that a wrong answer
(and, under the difference it made as the expected one, a third body of its length, and the
probe's own body under other headers, whose difference ends with its `bodies same` line), a
failed request, a placement past its time limit, a second pad of a wrong size, files that are no
longer what `plan.mjs` listed, a run `run.sh` must refuse and a counter that read zero each stop
what they must. Name a case to run it alone (`answers`, `failed`, `status`, `limit`, `map`, `inputs`,
`refusals`, `zero`). `map`, `inputs` and `refusals` start no server; `answers`, `failed`, `limit`
and `zero` start the base's first placement and require the default GET plan. In particular,
`failed` checks the original default GET, then runs only its diagnostic turn without the plan,
using its own path and expected 404. This lets `wrk` count 404 as an error; it does not change a
generated wire request or produce evidence for the plan. The `status` case runs real `wrk` on
loopback and checks that one wrong status fails the turn; it needs `wrk` on `PATH` but no
performance counters. The other cases can be selected independently with a declarative plan.
`inputs`, `refusals` and `zero` run `build.sh` and
`run.sh` on copies of the plan under `<work dir>/selftest`, so they build nothing and leave the
work directory's own build and results alone; `zero` puts a stand-in for `perf` that reports 0
first on `PATH`.

## The trend

`main` is read against the last release and against the newest previous row's exact head with
this kit, so earlier savings cannot hide a new cost ([CONTRIBUTING.md](../../CONTRIBUTING.md#pull-requests), Pull requests, item 2.1,
Trend). It has one plan, [`trend/plan.json`](trend/plan.json), one command and one page,
[`trend/README.md`](trend/README.md), which holds a row a run. On a quiet Linux host prepared as
above (`setup.sh` on a fresh Debian 13 host), in a full clone that has `main` and the release
tags as the remote has them:

```sh
git fetch --tags origin "+refs/heads/main:refs/remotes/origin/main"
nohup node bench/placement/trend.mjs <run dir> ><run dir>.out 2>&1 &
```

The fetch names both ends of `main`, so it brings `origin/main` up to date in a clone that
tracks another branch alone, where `git fetch origin main` leaves it as it was. `<run dir>` is a
directory the command makes: an absolute path without white space, outside the checkout by
where it really is (a link is followed), not there yet, in a directory that is. Leave the host
alone until the command ends. The row is then in `trend/README.md`, to be committed as it is,
and `<run dir>` is what its figures are read from, to be kept as any run's results are.
For [release evidence](../../docs/releasing.md#readiness-checkpoints), verify the row's head and tag
against the last release and candidate (or its preparation-only parent as the release policy
allows). Keep `row.md` and its receipts with the release record before committing the page
update, which would otherwise advance `main`.

The trend's plan is a plan as [the plan file](#the-plan-file) above, less what only a run can
give, with the rules that give it. A field that is not in this table is refused.

| Field | What it is |
| --- | --- |
| `trend` | `1`, the format `trend.mjs` reads. |
| `base` | `"release"`: the commit of the highest tag `vX.Y.Z` the checkout has when the run starts. |
| `head` | A remote's branch, `origin/main`, read as the checkout has it when the run starts. |
| `seed` | `"date"`: a workload's seed is the run's date in UTC as `YYYYMMDD` and then its place in the plan as two digits (2026120201 for the first workload of a run of 2026-12-02), so each run has seeds of its own and nobody chooses one after a result. One run a date: the date names the run's plan too, so a run whose date is not later than every row of the page is refused, and a plan has at most 99 workloads. That is the page in the run's checkout: nothing reserves a date across checkouts or between two runs made at once. |
| `threshold` | The rise the trend reports against the release, as a fraction (`0.02`), read on the lower bound. The maintainer settled it at +2% on 2026-11-27; [the trend's page](trend/README.md) says what that rests on and when it is read again. |
| `plan` | The plan, without `base`, `head` and each workload's `seed` and `expect`. Every workload's K is `"pilot"`: each run sizes K from its own pilot. `probe.dir` is a path from the trend's plan file and may lead out of its directory, since the run copies the probe beside its own plan. It copies nothing else, so no workload names a `request.script`. Each workload's `declared` says why it is in the trend and what it does not read. |

Before anything is made or run the command refuses, with exit 2: a run directory that is not as
above, a shallow checkout (the commits `main` merged since a row cannot all be listed from one)
or a partial one (a remote whose `promisor` is true, or `extensions.partialClone`: it lacks
objects and fetches them as they are read, so a run would build and list from what it does not
hold; the command's own git calls are made with `GIT_NO_LAZY_FETCH=1`, so one the check
misjudges fails at the object it lacks), a plan that cannot be read or used or whose probe is not
there, a page that is not the table the command writes with its rows newest first, or whose
newest row is of today's date or a later one (a dry run, which adds none, is not refused for
the date), a checkout without a release tag or the plan's branch, and a page that lacks a row
the plan's branch's copy of the page has (a fetch moves `origin/main` and not the page, whose
newest row is the head a run compares against). The release pair runs first.
The previous-head pair repeats the steps with the same probe, workloads and seeds, but with its
own base, answers, pilot-sized K and A/A, under `<run dir>/previous-head/`. Budget an estimated
6 hours of extra load turns for that pair if its K values match the 2026-12-10 row (62 and 37),
on top of a single-pair run of about 9.4 hours wall time. The extra estimate excludes builds,
verification and reporting; the new pair's own pilot can size a different K. No previous row
or a same-head row means no second pair. Neither does a previous row whose head is the release
tag's own commit (the full commit ids compared): the second pair would repeat the first, so the
release pair is read under both rules, the release's +2% and the previous head's strictly above
+0.5%, and a workload it leaves unread is unread in both; the row names the previous row and
says it was read from the release pair. A missing exact previous commit is `not read`. Each
step is one of the commands above with its output in the pair's `log/`:

1. It writes the run's plan from the trend's: the two commits, the seeds and a copy of the probe.
2. For each workload it resolves and builds a dry part and turns nothing, so a probe that does
   not build at the pair's base, or a side `build.sh` refuses for its sections, is known before
   any turn. That is all the dry build shows: a placement of a pilot or a gated part that no
   second pad fits is refused when that part is built, which for a gated part is after its
   pilot's turns. It then starts the two sides' unpadded binaries once and compares their
   answers as `turns.sh` compares a placement's, stopped at the plan's `placementSeconds` as a
   placement is. That limit is on this check, which the command adds; `verify.sh`, which each
   part's `run.sh` runs first, holds each placement's comparison to the same limit, gives
   each of its two starts of the base 100 readiness requests of at most a second, and stops
   each start with TERM and, if it is still running 5 s later, KILL. Each start runs under
   [`serve.mjs`](serve.mjs), the parent of the process the start command is (or execs), which
   sends those two signals to that direct child alone, through its child handle (a number it has
   not yet reaped cannot name another process), and stops it when `verify.sh`'s end of its input
   closes. So a signal during the stop does not cut it short, and a `verify.sh` killed outright
   still has that child stopped. `serve.mjs` gets an environment of `PATH` and `HOME` alone, so
   no `NODE_OPTIONS` holds it, and `verify.sh` waits for it about 15 s at most (it ends within
   about 10 s), then fails, saying the cleanup is unconfirmed, and signals nothing. Nothing the
   child started is stopped: after each stop `verify.sh` makes one connection to its port, of at
   most a second, and fails if anything takes it, so a listener left by a start command that does
   not exec its server is found, and fails the check, but stopping it is the operator's.
   `turns.sh` runs each server it starts, for a placement's answers and for each turn, the same
   way: under `serve.mjs`, which writes the server's process number for the CPU check and `perf`
   (the start command is exec'd, so that process is the server; `serve.mjs` waits idle on its
   input, on the driver's CPU), stopped through its input after the answers check, after each
   turn and however `turns.sh` ends, the placement's deadline TERM during the stop and a KILL of
   `turns.sh` included, waited for about 15 s at most and, once every server that stop ends has
   ended, followed by one connection to each of their ports that nothing may take (a port checked
   while the other server's stop still ran could be opened again in that time). Before its first
   start it makes one connection to each of its two ports, which nothing may take either. The deadline's `timeout` signals `turns.sh`'s whole
   process group, so its TERM reaches the servers too, and `serve.mjs`, sent it as well, stops
   each as it does when its input ends. The
   `curl`s in `verify.sh` and `turns.sh`, all to 127.0.0.1 and used only for readiness requests
   and the checks of a port, run with `--disable`, so a `.curlrc` (a retry, a header) changes
   neither a request nor its bound, and with `--noproxy '*'`, so no `http_proxy` or `ALL_PROXY`
   of the environment's answers for the servers, each bound to a second. The answers both
   scripts check are captured by `curl`, which `answers.mjs` runs with `--disable` and
   `--noproxy '*'` as well, `--globoff`, so a path such as `/{a,b}` is sent as it is and never
   becomes two requests, and `--path-as-is`, so a path such as `/root/../target` is asked for as
   written, not as `/target`: one request each, sending the `Host` line and the plan's header lines
   (`curl`'s own `Accept` and `User-Agent` left out unless the plan has them), bound to 10 s, its
   header lines kept as `curl` writes them and its body as received, and refused unless its final
   response has the plan's status. An interim `1xx` response (`103 Early Hints`) is not the
   answer's status, but its header lines are kept and compared with the final response's, so an
   answer with early hints differs from one without. The mask's checks (every masked header sent
   once, different in two starts, and within its stated range) read the final response's header
   block alone, from its status line to the blank line that ends it, so a masked header only an
   interim response or a chunked trailer sends is sent 0 times. A value with a control byte
   other than horizontal tab stops the check for any final header named in the mask, even without
   a stated range and even if another line gives a valid value. The comparison masks well-formed values
   in that final block alone, so an interim block and any trailers are compared with no header
   masked (every block, the final one included, is compared with each line's CR before its LF
   taken off and every `Date` line left out): two answers whose early hints preload different files differ, even when the plan masks
   `Link`, because nothing shows an interim block's value may differ between starts. Both scripts run `answers.mjs` with an
   environment of `PATH` alone (so no `NODE_OPTIONS` holds it) under `timeout`, 30 s (60 s for a
   placement's comparison, which takes three answers) and KILL 5 s after, and fail saying so when
   it is stopped. That stop reaches `answers.mjs` alone, so each command it runs has a bound of its
   own that outlives it: `curl`'s `--max-time`, and a `timeout` of 10 s, KILL 2 s after, around
   `diff`. `serve.mjs` publishes its
   server's process number by writing it to a staging file it creates new (`.pid.tmp`) and renaming
   that over the published path, so anything already at the staging path, a FIFO included, stops
   the server and fails the start instead of holding `serve.mjs`. A file or link at the published
   path is replaced; anything `rename` cannot replace, such as a directory, stops the server and
   fails the start. So a server that takes a
   connection and never answers holds neither script, nor a signal it has held off until that
   request ends, any longer.

   After the [shell key check](#shell-key), the previous head or the release may still
   answer differently from `main`, for instance when the page names a new runtime URL.
   Each pair keeps its own difference as the workload's `expect`
   for this run, but only when `turns.sh` reports one after both servers ended and nothing
   accepted on either port when checked (status 4 and
   its line `A and B answer differently; both servers ended and nothing accepted on either port
   when checked`): a difference after which a stop fails, is unconfirmed or is cut by a signal
   ends `turns.sh` 1, and leaves the workload not read. `turns.sh` likewise prints a passing
   verdict (`answers: same`, or as the expected difference says) and writes
   `answers/verdict.txt` only after that stop of both servers has passed. What the stop checks
   is limited: `serve.mjs` exits 0 only once Node reports its server's exit, which it does once
   it has reaped that process, so the server `serve.mjs` started (the process the start command
   is, or execs) has ended; and each port refuses one connection when it is checked. A process
   the start command leaves behind, rather than being or exec'ing the server, is not tracked: if
   it opens a port after that check, it is not seen. The start command must be, or exec, the
   server. `turns.sh` prints, after that stop, one line `turns: <workload>: handoff sha256
   <SHA-256>` naming `answers/handoff.json`, which `answers.mjs` wrote with the outcome (the
   same, as expected, or differ), the SHA-256s of `diff.txt` and `bodies.txt`, the applicable
   request and run bindings and the repeat digests, in one form
   (fixed key order, as `JSON.stringify` writes it, and a newline), which is read
   only when its bytes are exactly that form again, so a key given twice is refused; the trend reads
   the outcome, the difference and the bodies line only from files whose bytes have those
   SHA-256s, so a file put in place of one of them after the comparison leaves the workload not
   read. Each pair keeps `expect-<workload>.txt` for a difference and `bodies-<workload>.txt`
   for the two bodies' digests, under `<run dir>/` for the release and
   `<run dir>/previous-head/` for the previous head (none when the previous head is the release
   commit, whose pair is the release's). If the workload is read with a difference,
   the row says "answers differ as recorded". Nobody reviewed that difference: the run recorded it.
3. It runs each workload's pilot and then its gated part at the K that pilot sizes. After each
   part it rebuilds the expected schedule from the checked plan and, for the gated part, the
   pilot's result. It checks the saved schedule, then uses the same placement inventory and
   receipt checks as the standalone report, including both binary digests and the order of valid UTC
   starts and ends. It checks the post-stop handoff and verdict for every scheduled placement,
   so editing `plan/resolved.json` cannot hide missing evidence. It reads the bodies line through
   that handoff, not independently, and requires the two bodies
   the check kept: the pair's base on both sides of a pilot's or an A/A's placement, the pair's
   base and `main` in the change. `turns.sh` holds a placement of the change to the expected
   difference, which has the header lines that differ and a bodies line of the two bodies'
   lengths and SHA-256s (of the one body, when the headers alone differ), so a third body of
   the same length fails it there. A pilot's or an A/A's placement has no
   expected difference: `turns.sh` holds its two sides to each other, and this holds them to the
   body recorded for the pair's base.

   New `run-id` values start with `sealed-v2-`, and every placement records and must match that
   same ID. The answer handoff binds the plan, comparison, schedule slot, and both binary
   digests as well as the run. After the timed child exits successfully, the placement receipt
   binds the closed counts file to that same slot and answer seal. The runner reads the
   expected digests from the saved build list and hashes both selected binaries before dispatch
   and after the child exits, outside the timed turns. A mismatch leaves no completed placement
   receipt. Keep the build directory private and unchanged throughout the run; the checks do
   not lock its files between reads. Copying valid evidence from another slot or changing the
   recorded counts does not pass. The untimed verification proof also names
   this run, the padded binary and the SHA-256s of both binaries it compared. Both readers
   check that identity against the schedule's binaries and the saved build digests, so copying a
   different verification log and its matching files does not pass even if the answers are alike.
   The trend checks a gated report against its evidence before printing any figures from it,
   including the bounds of an unresolved A/A.
   For a planned GET, the answer seal also binds the path, expected status, ordered header lines,
   response mask and checked wrk script. The initial check refuses effective inputs that differ
   from the plan; the measured turns use those verified header lines. The report refuses changed
   saved headers, mask or status before reading counts. For a declared request, new seals
   bind the script, reply count, expected status and mask. For either kind, even without a mask,
   replay checks both stopped starts' captured headers and raw bodies against their seals,
   the planned status and mask, and the matching record in this run's verification log. The trend never opts into legacy replay.
   To inspect a historical part separately, use `report.mjs --legacy` on a copy.
4. It recomputes each part's report from its saved evidence and checks it against the exact
   saved `report.json` bytes before using the figures. It refuses non-regular evidence files and
   gives each report recomputation two minutes to finish. It keeps the row as `<run dir>/row.md` and then adds
   it to the page, which it replaces whole from a file written beside it.

A workload is read for a pair only when every step of its pilot and its gated part ended with status 0
and the gated part's `report.json` says it is this run's (the plan file's SHA-256, the two
commits and the workload), complete, at the K this run's pilot sized (the pilot is named by its
run id), with figures that are numbers, and its A/A resolved. Against the release a lower bound
at or above +2% is past the threshold; otherwise the release reading passes. Against the
previous head a lower bound strictly above +0.5% flags the row for release readiness, not for
pull requests. A release pass says the run did not show a rise of at least the threshold. It does not say
the cost is under it: a lower bound of +1.9% under a bound of +5% is a pass. Anything else is
"not read", with the reason in the row, never a pass: a probe that does not build at the
release tag, answers not compared in time or a comparison whose files are not what its handoff
sealed (one that found the answers the same leaves an empty `diff.txt`), a pilot that sizes no K, a step that failed whatever
report it left, a report that cannot be read, a placement with another body, an A/A that does
not resolve, a comparison without a bound. One workload not read leaves the other to be read
and the row to be written. Nothing is run again for its result. The kit's own page for a gated
part still reads its bound against +1%, as for a change; the trend's row does not.

What the command trusts is what the kit's own scripts wrote in `<run dir>` during this run, when
the step that wrote it ended with status 0. It does not defend against a file edited by hand or
by another process. It does guarantee that nothing it cannot read becomes a pass or loses the
row: such a workload is "not read", and the row is written. It reads a file a step left only as
a regular file of its own, never through a link, and never opens a FIFO, a directory or a device
there, so no file left behind can hold the run; and of an answers check that failed (any status
but 4 with its line), it opens nothing at all.

For a run past the release threshold the command drafts an issue, its title and body kept as
`<run dir>/issue.md`, with the pull requests `main` merged from the row before it to this one.
The list starts at the release instead when the page has no row, or when this run's head does
not descend from that row's commit (as after `main` was moved back), which the draft then says
in words. It opens nothing: whether the draft becomes an issue or is added to one
already open is for whoever made the run. A list git could not give is said to be unread, not
empty.

| Exit | What ended |
| --- | --- |
| 0 | No unread workloads or flags in this run. |
| 1 | At least one release or previous-head flag in this run, with no unread workloads. |
| 3 | An unread workload in either pair in this run: 3 outranks 1, and the issue is still drafted if a release-relative workload is past its threshold. |
| 2 | Refused, with nothing run, nothing made and no row. |
| 4 | `trend.mjs` itself failed, or the page cannot accept the row. Before writing, the command refuses a changed previous row or one with this run's date or later. It keeps the row in `<run dir>/row.md` even when it cannot publish it. Run and publish one at a time; two writes can still race. |

A run's exit status is not a release decision. At [release readiness](../../docs/releasing.md#readiness-checkpoints),
read every [trend row's](trend/README.md) previous-head reading from the last `main` release
through the candidate's row, with the interval and the check of each reading's previous row
that page gives. Each required comparison must pass for all workloads or have a recorded
maintainer decision for each flag (with a recovery issue) or unread workload (with a reason).
A later row never clears either. A row read from the release pair because the previous head is
the release commit has its previous-head comparison: that pair under the previous head's rule,
not figures inferred from release-relative rows.

`DRYRUN=1` makes every part a dry run: the row goes to `<run dir>/row.md` alone, marked, the
page is left as it was and no issue is drafted, whatever a report holds. It exits 0 when every
part ran to its end as a dry run, though nothing was read, and 3 otherwise.

What the command does not do: start or prepare a host, commit the row, keep the results, open
the issue, or review how the two sides' answers differ. The draft's list leaves each pull
request's `Request path:` line and counted cost to be added from its description, since the
command calls no service. It does not check that the host is quiet or that nobody logged in
while it ran.

## What each check proves

| Check | Where | What it shows |
| --- | --- | --- |
| The plan names its commits, thresholds and spread | `plan.mjs` | The file can be declared: base and head are full commits, each threshold is read or left, the spread is declared or not, and it has no field the kit does not read. |
| The files the plan names by path | `plan.mjs`, `build.sh`, `run.sh`, `report.mjs` | The probe that is built, the request script and the expected answer are, file for file, the ones listed when the plan was resolved, with no file or symbolic link more, and the results keep them. |
| The pad lists | `pads.mjs`, `plan.mjs` | The lists for K follow the fourth point: no size in both, the line phases and page quarters it asks. |
| One compile a side, the commit's own versions, LLD | `build.sh` | Every binary of a side is one build's link, and no dependency was resolved afresh. |
| The environment | `build.sh`, `turns.sh`, `verify.sh` | A build and a server see what the plan gives them and not the calling shell's variables (`env -i`); `build-<side>.env` and `verify/server-env.txt` in the results are what they saw. |
| The link run again is byte-identical | `build.sh`, `relink.mjs` | The captured link is the build's own, so a placement differs from it by its pads alone. |
| The record from the unpadded map | `map.mjs record` | Each input section of `.text` aligned beyond 16 bytes and each side's list, for the report. |
| The three refusals | `map.mjs refuse`, `build.sh` | A side the fifth point gives no reading across placements stops before anything is turned: for a section aligned beyond 64 bytes or a Rust-named section, before any placement is linked; for a placement none of the four second pads fits, as the placements are linked. |
| Functions moved by the pad | `layout.mjs` | A placement has its side's functions and the pad, the pad first, each moved by the pad, neighbours in order. |
| A shuffled link order | `links.mjs`, `relink.mjs`, `build.sh`, `layout.mjs --shuffled`, `report.mjs` | For a [shuffled class](#link-order), each placement is linked from its pad's seed, the same link run twice is byte-identical, and it has its side's functions after the pad, each at its unpadded address modulo its step, in an order other than the unshuffled one. |
| The second pad | `build.sh`, `map.mjs data` | With aligned code, the smallest of 16, 32, 48 and 64 bytes that puts `.data` where the rule says, with a line a placement. |
| The map check | `map.mjs check` | With aligned code, the placement's map against the unpadded link's by LLD's layout rule, in place of "moved by the pad". |
| Distinct SHA-256s | `build.sh` | No two placements of one build are one binary. |
| The host and the counters | `run.sh` | The plan's CPU model and CPUs, the CPU model of the A/A a K was checked from, a machine and boot record in `results/host-id.txt`, and every counter above zero and at 100% for an attached process, before any turn. |
| The mask | `verify.sh`, `answers.mjs`, `mask.mjs` | Every masked value differs between two starts of the base's unpadded binary; one with a stated range is also within it in every compared answer, including every reply of both starts. Both read each answer's final response's header block, never an interim `1xx` one's header lines or a trailer `curl` writes after it, and the comparison masks a header in that block alone, comparing the others with nothing masked. Only answers of the plan's status are evidence: one of another status stops the run. A masked header the two starts send alike stops the run, with a range or without. |
| Answers | `plan.mjs`, `verify.sh`, `turns.sh`, `answers.mjs` | Each placement answers as its unpadded binary, and a placement's two binaries alike or exactly as the plan's expected difference says, before its turns. The default GET is captured by curl; the declarative check compares every reply to the generated request batch, in order. Every fact about a reply is taken from the captured bytes, the headers' difference by the system `diff`. The kit writes `diff.txt`, `bodies.txt` and a handoff that seals the outcome and both files' SHA-256s. Anything already at a file it writes, a wrong status, a cut-short reply or a capture past 10 s fails the placement. `verify.sh` records a placement only after checking the handoff written for it. |
| Turns | `turns.sh`, `turn-tools.mjs`, `answers.mjs` | Every turn on a fresh start on the server's CPU or CPU pair, its `perf` and `wrk` output written to files created new for that turn and kept byte for byte. Each tool must exit within the turn's seconds plus five, measured from its own start. Failure or interruption while the tools are supervised stops the direct tools and publishes no row. A failed request, output that is not exactly one complete `RESULT` line of decimal counts and each counter once in a row that ends with a newline, or a counter that is zero or whose percentage is not `100.00` (or `100`) as written, fails the placement, and nothing is run again. |
| The results are the plan's run | `report.mjs` | Refuses results whose plan, pads, order, binaries, records or files named by path are not what the plan gives. |
| Eligibility and K | `pilot.mjs`, `plan.mjs --sized-from` | The A/A may size a run, on this plan's setup as far as item 11 below compares it, and the K passes under each model kept, at that K itself. A K nothing checked is said to be unchecked in every reading. |

The turn supervisor runs on the driver CPU and keeps the tool arguments and intended load window.
On a tool failure or loss of its shell, it sends TERM to the tools it still owns, waits up to two
seconds before KILL, and allows two more seconds to observe exit. It refuses an unconfirmed cleanup.
The tool failure and its shell cleanup record use `turn-<pair>-<side>.perf.tools.log`, not an
unread stderr pipe. The placement runner names that log on failure after the turn shell exits.
It does not signal unrelated processes or recursively stop a substituted tool's descendants; the
stock `perf` command's `sleep` is itself bounded, and the placement's outer deadline still covers
the whole group. The new supervisor is a changed apparatus input, not evidence of unchanged timing.

`report.md` states, for each threshold the plan declares, pass, miss, not resolved or no bound, or
that this run does not read it; both readings of the A/A; the benefit side when one is declared;
whether the A/A records a spread; every measure across placements; every placement; and each
side's aligned sections, its list and the second pads' lines.

### Fixed-K curtailment (shadow only)

For a complete, non-dry ordinary gate, the reports also show when the threshold verdict would
have become fixed if the unseen measurements could have taken any valid values. A *paired
placement* here is one index in the seeded order after both the A/A and the change have run at
that index. A look at paired placement `t` ends at schedule sequence `2 * t`. Each look keeps the
original K and ranks, not the bound of a smaller sample. It uses unrounded cycle changes and
reverses each A/A turn-pair's ratio before taking the swapped placement median.

In `report.json`, `gated.shadowCurtailment.checks` records the first paired placement (`turn`)
that forces each fixed-rank test to hold or not (`holds`), with that check's `rank`, `operator`
and `threshold` (a fraction). It checks both A/A upper bounds and only the change thresholds
in `reads`. A reduction also checks both A/A lower bounds. `outcomes` gives the first fixed turn
for A/A resolution and each declared reading, including the reason a reduction did not pass.
For example, an A/A that cannot resolve settles a declared margin without needing the change
bound's threshold test to be fixed. `settledAt` is the earliest turn when all those outcomes are
fixed. Each check's `verdictSettled` says whether that turn had already been reached when the
check itself became fixed.

This is a replay diagnostic, not a stopping rule. The runner still attempts all K paired
placements, and the saved verdicts and numerical bounds are unchanged. The trend row's own
decision compares the change's lower bound against the trend threshold; it is not one of the
shadow outcomes and still needs all K. A gated A/A reused to size another run also needs all K
for its eligibility and sizing checks. The shadow does not predict failures or drift in an unrun
suffix or establish a spread or numeric bound from a prefix. It is omitted for incomplete or
refused evidence, non-finite gate medians, pilots, dry runs and balanced-phase blocks.

For gates that now get a shadow section, `report.mjs --legacy --recompute-digest` will not match stock
report digests published before the section was added. Use the original kit version to verify
those digests.

## What it does not do

1. It does not declare a plan. Posting the plan on the pull request or issue, or pushing it under
   a tag, before the run is the author's; the kit records the plan file's SHA-256 in every result.
2. It does not test a single build's reading against a recorded spread or the default band, or
   check that a run's setup matches a recorded spread's. `reads` is the author's statement of
   which thresholds that test left inside.
3. It records no spread: a pull request that changes the Choice does.
4. It reads a probe that Cargo builds and names `probe`, not the image
   `bench/fullstack/count.mjs` starts.
5. It cannot see how the C code a side links was built: the plan's `probe.env` and `probe.build`,
   each build's environment and each side's captured link line are in the results for a reviewer
   to read. Cargo's own config files outside the probe (`$CARGO_HOME/config.toml`, a
   `.cargo/config.toml` in a directory above the work directory) are read by a build and are in
   neither that environment nor the list of files: `results/host.txt` names the ones that exist
   when `run.sh` runs, and the kit checks none of them.
6. A work directory holds one workload's part and builds its sides itself, so two workloads of a
   plan are two builds of each commit.
7. It does not check that the host is quiet or that its CPUs are whole cores: `results/host.txt`
   records `lscpu` and the thread siblings.
8. Item 2's affected-route, memory and waiting measurements are other tools'.
9. It does not check a K given as a number unless `plan.mjs` is given results of this kit to check
   it from (`--sized-from`). Without them it prints what the plan's `sizedFrom` says and marks
   every reading "K not checked by the kit"; whether that K meets the sizing rule is then the
   author's to show and a reviewer's to check.
10. It does not know whether a part of a plan has been run before. It refuses a work directory
    that already holds results; a second run in another work directory or on another host, or
    results thrown away, it cannot see. Running each part once and keeping what it left is the
    author's. When the [machine-and-boot rules](../../CONTRIBUTING.md#workloads-on-separate-hosts)
    call for posted IDs, run `sh run.sh --host-id` from the kit directory on each host before that
    host's first turn. It prints the same fields as `results/host-id.txt` without running a probe:
    model, microcode, kernel, OS, `machine-id` (the SHA-256 of `corten-placement/v1`, a newline,
    the Linux machine ID, and a final newline) and `boot-id` (the Linux boot UUID). Put those two
    IDs in the posted plan or assignment, alongside the host label if assigned, not in
    `plan.json`. The kit enforces the exact CPU model in `plan.json` for a split plan but does
    not enforce the posted assignments. Match each `placement.txt` to its
    part's run ID and check its UTC `started` and `ended` lines for overlap between parts on one
    host. Two labels with one boot ID share one running kernel: their parts must not overlap.
    Equal fingerprints alone do not identify one machine: cloned images can carry the same
    machine ID. The boot ID distinguishes their running instances. The record does not attest
    quiet or physical hardware. Older receipts lack the IDs; model and timestamps alone cannot
    show that two parts ran on the same machine.
11. It compares an A/A's setup with a plan's only so far. For a K from the plan's own pilot: the
    workload, the plan file and the files it names by path, which is everything a plan says, and
    the CPU model.
    For a K given as a number, whose A/A may be another plan's: the workload's name, R, the
    request, the start command, the load, the mask, the build command and the build's
    environment, the probe's files and the request script, and the CPU model. Those fields are
    compared as the two plans write them, the order of fields and the case of letters included:
    a plan whose request, load or mask entry has its fields in another order than the A/A's
    plan, whose mask names the same headers in another order, or which writes a masked header's
    name in another case, is refused as another setup though it sets up the same run. The
    build's environment alone is compared by name, in whatever order each plan writes it. Not
    compared for a number, and so a reviewer's to compare from the two plans and
    `results/host.txt`: the base and the head (an A/A read earlier is on an earlier base by the
    rule's design, so the base cannot be asked to match), the tree's paths, the toolchain, the
    binary's path under the target directory (`probe.binary`), the pinned CPUs (except that a
    two-worker run must match the earlier server CPU pair), the status the answers must have,
    the time limit, the expected answer (an A/A has none), and what no plan says: the kernel,
    the host's settings and its neighbours.
12. It shows that a masked header differs between two starts of the base's unpadded binary, not
    of every binary. And it takes "can differ between starts" as "did differ between those two
    starts": a header with a range that can differ and did not in the two starts the kit made
    stops the run at `verify.sh`, before any turn, though the rule's own example (`kept` and
    `Age`) may be such a header. The author can leave it out of the mask when the workload always
    sends that value; whether a range may stand on the plan's word when two starts agree is a
    question for the rule, which the kit does not answer.
13. `report.mjs` takes each recorded turn's counters and `wrk` result from the counts `turns.sh`
    wrote after checking them. For exact 304 workloads it also derives those counts from the raw
    turn logs and requires the counts and order to match the CSV; it does not reread raw turn
    logs for other workloads. For two workers it also reads the sealed worker observations
    described [above](#two-workers).
14. It neither declares nor takes the counts of the catalog's `page` and `json` that item 2 asks
    of a plan that reads a probe across placements. The plan file has no field for them, so they
    go in the posted plan, before the plan's first turn and before either count is taken. See the
    [assignment and receipt rules](../../CONTRIBUTING.md#workloads-on-separate-hosts) for the
    count's host. Nor does it check the workload such a plan names for each target: a workload's
    `declared` can carry the match and its reason, which the report prints as written. A workload read for
    that case after one build read its margin outside names the margin in `reads`; the report's
    pass or miss for it then says only whether the target comes under the case, and the single
    build's reading stands.
15. It cannot verify a protocol switch or prove one connection per request. At plan validation,
    the legacy GET form accepts `Connection: upgrade` with `Upgrade: websocket`, or
    `Connection: close`, and can name status 101. `turns.sh` passes those headers to `wrk`.
    The declarative request form refuses these connection headers and requires a final status
    that allows HTTP content, so it rejects 101. Curl can record status 101
    and the bytes that follow. Fresh capture and v2 replay refuse another HTTP
    response block after the 101, even inside the switched stream: a status line,
    well-formed fields and a terminating blank line. Otherwise those bytes are opaque:
    v2 compares them between starts
    and between A and A-again, but does not validate WebSocket frames. It does not prove
    one connection per request under load. `wrk` supplies no count of
    requests per actual connection. In the measured trial with `wrk` 4.1.0 and the
    request-cost kit at `db10054bd` built against `304b5841d`, the WebSocket handshake to
    `/socket` reconnected under load but registered one read error for each request (83,935 of
    each in a configured five-second turn on four connections, with `own_http1` on). `wrk`
    checked neither the 101 nor the close frame, and the placement kit refuses a turn with a
    socket error. With `Connection: close` and a length-framed `ok`, `wrk` reported 87,837
    requests and no socket errors, which does not verify connection turnover.

## What is this host's alone

The scripts assume, and nothing in a plan changes: an x86-64 Linux host (a pad is bytes of `int3`,
`0xcc`); ports 18081 and 18082 on 127.0.0.1 for a placement's two servers (`plan.mjs` writes
them to `resolved.sh` as `PORT_A` and `PORT_B`) and 18083 for `verify.sh`'s, free when a run starts; `cc` on `PATH` as the C compiler that assembles the pads
and that `rustc` links through (`wrap/cc` runs `/usr/bin/cc` after recording the link); a probe
binary named `probe`; `/proc/cpuinfo` for the CPU model; a valid `/etc/machine-id` (32 lowercase
hex digits, not all zero) and `/proc/sys/kernel/random/boot_id` for the host record; and, for
`setup.sh` only, Debian 13's package names. `run.sh` refuses invalid IDs before creating run
results. `get.lua` and the generated request script are `wrk`'s Lua.

## Carried files

`link-capture.mjs` is the placement sizing kit's file byte for byte (tag
`evidence/placement-sizing-1999`) and `get.lua` is the one under the tag `evidence/deadline-timer-2`.
The ordinary pad lists and the models still match the sizing kit's; `pads.mjs` now also generates
balanced lists and `size.mjs` refuses to treat a block run as individual placements. These files keep
what this kit does not use: `pads.mjs --check` and its header speak of that kit's `plan.env`, and
`size.mjs --legacy --reproduce` needs that tag's `prior/` files. `stats.mjs` and `pilot.mjs` began as the
files of those names under the tag `evidence/deadline-timer-2`; about a fifth of each is carried.

## Tests

`npm run check` runs `pads.test.mjs`, `stats.test.mjs`, `map.test.mjs`, `report.test.mjs`,
`answers.test.mjs`, `trend.test.mjs` and `verify.test.mjs` without a bench host. The Linux
fixture that runs the full dry-run pipeline skips without a valid `/etc/machine-id`. Two test
files read earlier runs' kept files under the tags `evidence/placement-sizing-1999` (an A/A's counts) and `evidence/placement-aligned-code-6`
(the maps), which are too large for `bench/`; in a checkout without those tags they fail with the
`git fetch` that brings them ([`tags.mjs`](tags.mjs)). The tests also read their fixtures'
historical base commits, such as the example plan's `e2d0c464e`, from the checkout, since the kit
refuses a fixed-class plan 1 whose base it cannot read: run them in a full clone, or fetch those
commits first.

`trend.test.mjs` keeps a full-size mock schedule for the end-to-end run. The malformed-report
and single-record refusal cases use smaller valid schedules, with the same saved-evidence readers.

`answers.test.mjs` runs `answers.mjs` on servers of its own. Its declarative batch tests
hold all replies until a single connection has sent all requests. The Linux comparisons check
that a reversed pair or changed final reply fails, including status, body and mask range.
Set `PLACEMENT_TEST_WRK` to a local wrk binary to check that it sends the exact same
length-framed and chunked POST batches to a loopback stand-in. The curl captures and system-diff comparisons need
Linux, `curl`, `diff` and `timeout` and are skipped elsewhere: the one request sends the `Host` line and the
plan's header lines alone, to the path as written (one request for `/{a,b}` or `/p[1-2]`), and
reaches no proxy of the environment's; an answer of another status is refused by the comparison and
by a start, the final response's status counting (`103` then `503` is refused as `103`, and `103`
then `200` accepted as `200`); a `diff` that stalls is gone within its own bound once the
`timeout` around `answers.mjs` has stopped it; the difference, the lengths, the SHA-256s and the kept
bodies come from one request per answer, and the difference is the system `diff`'s of the masked
headers; a header that differs only in its whitespace (`X-Test:\t alpha  ` against
`X-Test: alpha`), a change after the 1,000th header line, and lines B,A,B against A,A,B (`2c2`)
are each found as `diff` finds them; a header byte that is not UTF-8 (`0xe9`) is kept in the
difference byte for byte and matches it as `expect`; an answer cut short or never sent is refused;
something put at `diff.txt` or at a capture's files just before they are made (a link to
`/dev/null`, to the expected difference or nowhere, or a file) is refused and never written
through. On any platform: a handoff refuses a regular file put in place of `diff.txt`,
`bodies.txt` or `handoff.json`, another outcome, and a handoff in any other form (a key twice,
pretty-printed, reordered, no newline); and a turn is recorded only from exactly one complete
`RESULT` line and newline-ended `perf` rows at `100.00` or `100` as written (not `100oops`,
`99.99`, `99.99999999999999999`, `100.0`, `1e2` or `+100`), its output kept byte for byte, a
NUL included.

Two shell scripts are run, and only on Linux: `trend.test.mjs` runs the trend's answers
check, which is `turns.sh` with no pair turned, on servers of its own (the same answer, two
bodies of one length, a third body of that length under the difference the two made, a
difference in a header alone and, under it, another body both sides share, a difference in two
headers with one between them, whose first hunk alone, expected, must fail, a `diff.txt` that
cannot be written, an empty file, a link to `/dev/null`, a lone first hunk or a link to the
expected difference put at `diff.txt` by a server while it answers, which must fail and leave
that file as it was, a stand-in `diff` that replaces B's body with a third of the same length,
which must change nothing, headers that differ only in their whitespace or after the 1,000th
line and the B,A,B lines, each found as `diff` finds them, answers of another status under a stand-in `head` that prints a
`200` line, which must leave no verdict, no handoff and no counts, an answer cut short, a side
that never answers, answers that differ after which a start command that forks its server
leaves it listening, which must not read as a difference, and a proxy of the environment's
that answers everything, which no request may reach), on a CPU the test may run on, and fails
saying so when the kit's two ports are in use. Its trend runs, with a stand-in for the kit, also
refuse a regular file put at `diff.txt` or `bodies.txt` after the check, another outcome
sealed, a handoff with a key twice, and a FIFO there, and keep a recorded difference that is not
UTF-8 byte for byte in `expect-<workload>.txt`. It also runs `turns.sh` itself on two servers that ignore TERM: after
answers that are the same, sent TERM while it stops them after answers that differ (which then
must say no difference), sent TERM alone while a readiness request waits on a server that takes
the connection and never answers, and under the check's own deadline, whose TERM reaches the
whole process group, it must have both stopped within a bound, and leave nothing on the kit's
ports, by the time it exits; killed outright while they run, while `answers.mjs` waits on B's
answer, or while B's start waits to open its log (a FIFO there), it cannot wait for them, and
`serve.mjs` stops them after it has ended, within a bound the test counts from the KILL (9 s).
With a server that ends at once on TERM but leaves a process that opens its port again 1.5 s
later, while the other's stop takes 5 s, it must fail, after answers that differ and after the
same, rather than say the stop was confirmed; and with something on its port that takes a
connection and never answers before it starts, it must refuse at once and start no server. With
stand-ins for `perf` and `wrk`, a turn's output must reach the raw log byte for byte, a NUL
included; two incomplete `RESULT` lines, a percentage of `100oops` or `99.99999999999999999`,
or a `perf` row cut before its newline must record no row; and a second turn whose `perf` writes
nothing must fail rather than read the first turn's output.
`verify.test.mjs`, which `npm run check` runs too, runs the second, `verify.sh`, and with a plan
of no placement, on a base that ignores TERM: after its two starts, ended by a failed request
while the base runs, sent TERM while it stops the base after a request that succeeded (which
must then fail it) and killed outright while the base runs, it must have the base stopped within
a bound and leave nothing on its port; it must fail when a start command forks the server and
leaves it listening, give each readiness request to a base that never answers at most a second
under a `.curlrc` that asks for retries, send no request to a proxy of the environment's, keep a
caller's `NODE_OPTIONS` from `serve.mjs` and `answers.mjs`, stop an `answers.mjs` that stalls and
ignores TERM at 30 s and fail with nothing left running, stop the server and fail at once when a
FIFO is at `serve.mjs`'s process-number file, and, with a stand-in `serve.mjs` that does not end when
its input closes, fail about 15 s later saying the cleanup is unconfirmed, signalling nothing.
With a placement, its starts and `turns.sh`'s comparison must send the same one request, answers
of another status must be no evidence for the mask though they differ in the masked header, and
a placement whose bodies line or verdict is not what `turns.sh` sealed must not be recorded. Each
of its servers ends by itself within a bound, so no test signals one by its number; and
`serve.mjs` on its own, which must stop a server when its input ends (KILL 5 s after TERM for one
that ignores TERM), and end at once, saying so, when its server ends before it is stopped. What
`build.sh`, `run.sh`, `verify.sh` and `turns.sh` refuse otherwise is held by the selftest alone,
on a host that has `perf` and `wrk`, and by nothing in `npm run check`. The selftest's `inputs`
case holds `build.sh`'s four checks of the files named by path and `run.sh`'s two, `refusals`
holds `run.sh`'s refusal of results already there, of binaries built for another part and of
another CPU model, and `zero` holds the above-zero test of the counters before a run and in a
turn. Held by a whole run on a host and by no case: the counters at 100% as `perf` itself reports
them, the answers of every placement against its unpadded binary, a masked header that does
differ between two starts, and the probe's source and each build's environment reaching the
results.

Three runs of the kit on a host with `perf` and `wrk` are kept, each a test of the scripts and
read for nothing. What they turned is `main` at `e2d0c464e` against itself with the example
probe, and nothing else.

1. Under the tag `evidence/placement-kit-3`, by the kit at `556b23d53`: the selftest's seven
   cases, and a gated part built and turned at a K that `plan.mjs` sized from an A/A. It was
   not a dry run: K = 93, 186 placements of 4 recorded pairs and 2 s turns, declared in its plan
   as a test of the kit and not a reading, ended `complete`. `node report.mjs --legacy` reads its
   results and prints the page kept there.
2. Under `evidence/placement-kit-2`, by the kit at `2839ccda6`: a dry run of a pilot part and of
   a gated part, the selftest, a masked header with a range through `verify.sh` behind a
   stand-in, and one part that was not a dry run, a 30-placement A/A declared as a test of the
   kit, from which the K of 93 above was sized. `node report.mjs --legacy` reads its three complete
   results (`a-pilot`, `a-gated`, `t-pilot`) and refuses the fourth (`alike`), which ended
   `verify-failed`, as its plan was written to.
3. Under `evidence/placement-kit`, by the kit at `88c4e26cd`: a dry run from before a run's
   results held the list of files the plan names by path. The `report.mjs` of that commit reads
   its results, and this one even with `--legacy` refuses them, as it refuses any results without that list.

Apart from those tests, the kit has made four [trend runs](#the-trend) that read workloads.
The first, kept under `evidence/trend-2026-11-26`, read `056aba61c` against `v0.2.0`. Both
100-placement pilots sized their gated parts, at K = 60 for `plain` and K = 28 for `unstaged`.
Every part ended complete and both A/As resolved. So the sizing check has run on a pilot of
more than 30 placements, and gated parts at a sized K whose sides differ were built, turned
and reported.

The second, kept under `evidence/trend-2026-12-03`, read `380ead3e1` against `v0.3.1` for
`unstaged` alone, with a resolved A/A at K = 26. It was the first trend run with an ineligible
pilot and a workload not read. The `plain` pilot read all 100 placements, but its lag-1
permutation test gave p = 0.045, below 0.05. As the [reading rules](#the-trend) require, it sized
no K, no gated part was planned for `plain`, and the row is not a pass. The dry run exited 0
and read nothing.

The third, kept under `evidence/trend-2026-12-10`, read `940e4df7f` against `v0.3.2`. Both
100-placement pilots sized their gated parts, at K = 62 for `plain` and K = 37 for `unstaged`.
Every part completed and both A/As resolved.

The fourth, kept under `evidence/trend-2026-12-14`, read `0b961beb8` against `v0.3.2` at K = 8
for `plain` and K = 13 for `unstaged`. It was the first to compare with the previous head as
well. Against `940e4df7f` it read `unstaged` at K = 11. Each of the three 100-placement pilots
sized its gated part and all three A/As resolved. The previous head and the candidate answered
`plain` differently, so the kit ran no pilot for that pair and exited 3 with the row written.

The third and fourth runs keep the preparation output from `setup.sh`.
The first dry run's host was also prepared by `setup.sh`; the other two
tests borrowed a host with no git. The first two trend runs' operators report that `setup.sh`
prepared their hosts, but their tags do not keep its output.

What no kept run shows:

1. A gated part in which a side has code aligned beyond 16 bytes, so that each placement's
   second pad is chosen. None of the four trend runs has such a part, the part the tests turned
   had one commit on both sides and none, and the first dry run linked 18 placements with a
   second pad and turned none.
2. A workload of Corten's own with a masked header that has a range (item 12 of
   [what it does not do](#what-it-does-not-do)). The trend's plan masks no header.
3. A run read with records showing that nobody looked in on it. In the two later tests a login
   was made on the host while turns ran, in the third only to ask whether the run's process was
   alive. The procedure asks the operator to leave the host alone. The first two trend runs'
   operators report doing so. For the 2026-12-10 trend the operator checked progress over SSH
   near the end of the last gated part. The kit reports both workloads as read, but this does
   not show a run left alone from start to end.
