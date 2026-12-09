# Catalog multicore guest preflight

For the proposed c-32 Catalog calibration, check the proposed role placement on
the Linux guest before starting any app or load. This read-only command does not
start a process on another host or confer campaign admission. For example, if
the guest CPU IDs and sibling mapping support the proposed split:

```sh
node bench/workloads/multicore/host-placement.mjs 0-1 2-3 4-23 24-31
```

The arguments are the expected housekeeping/observer, upstream, load-generator
and reserved application CPU lists. The probe requires respectively 2, 2, 20
and 8 CPUs covering the exact observed online set, with no overlap. CPU 0 must
belong to housekeeping, where the control guardian runs. The probe reads
each CPU's Linux `thread_siblings_list` twice and rejects a changed sample, a
missing or inconsistent sibling group, or a group split across roles. At width
1, 2, or 4 the remaining application CPUs stay reserved, not assigned to the
generator or upstream. The output lists the observed sibling groups and nested
application masks to record with the untimed observation.
Widths count Linux CPU IDs, not cores; a wider mask may use multiple siblings
of one core.

The check sees only what the guest exposes. A singleton sibling list does not
prove a dedicated physical core, and two snapshots are not continuous evidence.
It does not set affinity or quotas or prove that housekeeping stays within its
proposed mask. The actual host identity, runtime CPU and memory limits,
per-workload headroom, source binding and ownership checks remain separate.
Do not treat success as qualification or use the output to repin an existing run.

## Check the running participants

During an untimed trial on the same Linux Docker host, run the following once
the app, two-worker upstream container and generator are live. Use the full
container IDs, in that order, and the common `run.corten.catalog` label:

```sh
node bench/workloads/multicore/pilot-cgroups.mjs 8 CATALOG_RUN_ID APP_ID UPSTREAM_ID K6_ID
```

The endpoint pilot accepts only 1 or 8 application vCPUs on the fixed split
above. It checks that the three exact running containers have the expected
ownership, quotas and pins; then checks their effective cgroup CPU sets, CPU
quota ancestry and hard memory limits (1 GiB for the app, 512 MiB for the
upstream and 2 GiB for k6). It refuses a finite shared parent CPU or hard-memory
limit rather than attributing all of that capacity to one participant. CPU role
placement and Docker identities must still match at the end of the observation.
For each role, the sample must be within that container's lifetime, and its
primary must still be in the populated, unfrozen cgroup after reading memory
limits. Keep the JSON with the private calibration evidence.

This observes the configured limits, not actual CPU use, memory pressure, or
generator, upstream or application headroom. It does not verify upstream
workers, per-thread app topology, image equivalence between widths or continuous
isolation. Those checks and a saved approval, launch and replay binding must
still precede any official pilot. This command never starts or changes a
container, reservation or workload.
