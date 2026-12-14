# Mixed Production Result Checks

The runner builds `summary.json` while the work runs. There is no second
qualification step on the published data.

- The source archive comes from the measured Git commit. The host checks
  the Docker context, deployment, image labels and the mounted harness and
  dependency files. A different source or a changed dependency fails the run.
- Each functional cell comes from its own response. The host checks the
  response body or filtered DOM observations, discovered form, actual POST
  and independent state reads against the request. Credentials and the
  transport used to submit the form are not publication inputs.
- Each source has a bounded production precheck, calibration and steady
  windows. The host checks warmup and timed operations in client order,
  including HTTP clocks, complete cycles, and upstream completion or
  cancellation. It pauses the app before the last independent upstream read.
- Generator and upstream CPU, event-loop delay, resource samples and drain
  time limit which windows count as measured. A rejected window may still
  have an achieved rate. It is a diagnostic, not a comparison.
- `participants` names the app, stage, source, role, immutable container and
  image IDs, observed lifetime, exit status and removal. The runner checks
  actual commands, CPU and memory limits, mounts and network namespace.
  It removes owned containers by ID and checks final inventories. Uncertain
  cleanup, missing work or an input mismatch blocks comparison.
- Raw operation files, CPU readings and logs are for diagnosing failures.
  The stored tree is bounded to 100,000 entries and 1 GiB, with at most
  32 MiB per timing JSON file. A storage failure is not an app result.

The [group guide](README.md) describes the plan and comparison limits.
