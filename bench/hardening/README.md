# Native Hardening

This group asks whether a deployment can serve an ordinary marketplace read before
and after a request hits a boundary. It is not a throughput ranking. Corten, ASP.NET
Core, Spring Boot, Next.js Pages Router, Django, Express, Gin, Drogon and Topcoat use
their native matched production adapters. Each runs directly and behind the reviewed
edge, with records read either from the fixture or over HTTP from a private upstream.
Keep these four configurations separate: a response from a proxy does not establish
how the application alone behaves.

| Phase | What to read from the result |
| --- | --- |
| Request timeout | Does an ordinary read complete before the client deadline when the private dependency is delayed? Can the next ordinary read return the right record? A client deadline does not prove the server enforced a timeout. |
| Request limit | How does the endpoint handle one complete request at the configured header boundary? Compare it with ordinary reads before and after. Acceptance is not an apparatus failure; rejection alone does not identify which process imposed a limit. |
| Dependency recovery | How long after the upstream restores its normal delay do five consecutive correct reads return to baseline latency? Fixture reads must not use the upstream and cannot establish a recovery time. |

The [native plan](plan.mjs) fixes the cases and budgets. The full matrix, including
missing native features, unsuccessful responses and failed checks, stays in the
evidence. Functional parity, the process inventory, terminal liveness and owned-resource
cleanup have separate checks. A bad control or missing receipt cannot be reported as
a framework failure. An unavailable measurement is not zero.

If ordinary reads succeed but the deployment has no discoverable health endpoint,
its terminal liveness check is unsupported. A discovered endpoint returning an
error, a process observed to have stopped, or an incorrect follow-up read stays a
failure; a missing endpoint does not erase it.
If no candidate health path succeeds, a completed HTTP 5xx during discovery
is reported with its path and status rather than as an absent feature. A
confirmed failure before timing counts against the app, not as a timed result.

Qualification applies only to the checked features. The runner does not test
incomplete requests, connection caps, large bodies or server-enforced deadlines.
A passed row is not evidence that those protections exist.
Connection-flood resistance: not measured.

Use the [remote runner](../REMOTE.md) to run this group on a throwaway host.
For a deployed-edge case, nginx accepts the public `localhost:8080` authority
and forwards the original `Host` and `Origin`. The app receives the exact
`MARKETPLACE_PUBLIC_ORIGIN=https://localhost:8080` configuration; native direct
preflight still reaches the app at `http://127.0.0.1:8080`. The proxy strips
client-supplied forwarding metadata about the public authority and scheme. It
does not translate `Origin` or provide the application's CSRF protection. This deployment
differs from r96, where nginx forwarded its internal upstream name as `Host`.
The Corten marketplace adapter also requires the exact configured origin on
alert writes to the public authority; its direct listener retains the native check.

```sh
node bench/remote.mjs --group hardening
```

Before the first cell, the runner prepares its Node upstream, Playwright checker,
nginx edge and OpenSSL certificate images. It reuses successful local lookups
and otherwise makes one bounded pull of the same reference. The Playwright
reference follows the pinned browser-driver version. That container supplies
Chromium and its libraries; new dedicated Hardening cloud runs do not install
a second Chromium on the host. The runner records and
uses the inspected image IDs; failure here is an apparatus failure, not a
framework result. This setup does not warm any measured endpoint or alter the
request schedule.

The runner checks the actual container commands, image IDs, CPU and memory
limits, mounts and network namespace against the cell that launched them. It
checks terminal health before removal and verifies cleanup by original ID.
When explicit CPU placement is active it also checks effective Linux cgroup
sets at both boundaries of the probe, not continuously.

Publish the collected summary with
`node bench/results/publish.mjs hardening <remote-run-directory>`.
`groupReady` describes observation of the entire matrix, not production
qualification. Each adapter has 12 cells. The report shows how many were
observed, the separate qualification verdict and any missing features.
