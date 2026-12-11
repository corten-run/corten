# Placement turn timing

These are the six pilot and five gated `results/progress.log` files for
[#3049 Bind planned JSON reads at startup in App](https://github.com/corten-run/corten/pull/3049),
base `ba8aeb9643`. These parts ran serially. The `planned` pilot sized no gate.

The logs are unchanged members from the two retained archives. This tag does not contain the
archives or the rest of their contents. `SHA256SUMS` checks every published log (`sha256sum -c
SHA256SUMS` from this directory).

| Source archive | Members kept | Archive SHA-256 |
| --- | --- | --- |
| `phase2-pilot-control-evidence.tgz` | `evidence/3049/pilot-*/results/progress.log` | `bc5ea4341d1133a1c2731e0ec33219cef85d79f4054e18fc8e37da60ee6b3fb9` |
| `phase2-gated-control-evidence.tgz` | `evidence/3049/gated-*/results/progress.log` | `43a963f8f320a8ee1c595776e466d020cf82afe8c2ac762dc40c355b66faf4f2` |

For each part, subtract `turns start` from the last completed placement's UTC time, adding one
day if it crossed midnight. These measured seconds exclude builds, qualification, provisioning,
idle time and catalog counting.

| Workload | Pilot seconds | Gate seconds | Sum of turns (s) |
| --- | ---: | ---: | ---: |
| `planned` | 4,002 | - | 4,002 |
| `core` | 4,003 | 3,203 | 7,206 |
| `pipeline` | 4,004 | 9,530 | 13,534 |
| `staged` | 4,001 | 2,803 | 6,804 |
| `page` | 3,999 | 3,365 | 7,364 |
| `control` | 4,004 | 3,530 | 7,534 |
| **Total** | **24,013** | **22,431** | **46,444** |

The replay is an estimate, not a second run. Assign two workloads per host and take the
largest of the three sums. The host with `pipeline` is always the longest: paired with
`planned` it would take 17,536 s (4.87 h), the shortest replay in hindsight. Paired with any
other workload it would take 20,338 to 21,068 s (5.65 to 5.85 h). No turns are removed.
