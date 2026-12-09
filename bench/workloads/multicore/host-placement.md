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
