# Standalone benchmarks on a remote host

From a checkout with Node, Git, tar, doctl, SSH and SCP:

```sh
git fetch origin
node bench/remote.mjs --group json-api --dry-run
node bench/remote.mjs --group fullstack-browser --ssh-key 123 -- --apps nextjs
node bench/remote.mjs --cleanup --age-hours 24 --dry-run
```

Omit `--dry-run` only when ready to incur DigitalOcean charges. The default is
the local `origin/main` ref and the current doctl context. Use `--commit` to
select a different local commit and `--context` for a different account. Pass
`--ssh-key` (or set `DOCTL_SSH_KEY_ID`); otherwise the script requires exactly
one registered key. Its private key must already work with ordinary batch-mode
SSH (for example through your SSH agent). SSH trusts the first host key for the
new address and pins it for the rest of the run. Do not pass credentials as
runner arguments.

| Group | Entry under `bench/` | Default size | Wall limit |
| --- | --- | --- | --- |
| `json-api` | `json-api/run.mjs` | c-32 | 12 h |
| `catalog-page` | `catalog/run.mjs` | c-16 | 12 h |
| `localized-marketplace` | `marketplace/run.mjs` | c-8 | 12 h |
| `fullstack-browser` | `fullstack-browser/run.mjs` | c-8 | 8 h |
| `mixed-production` | `mixed-production/run.mjs` | c-8 | 8 h |
| `hardening` | `hardening/run.mjs` | c-8 | 6 h |
| `live-delivery` | `live/run.mjs` (native mode) | c-8 | 4 h |
| `recoverable-live` | `recoverable-live/run.mjs` | c-8 | 4 h |
| `client-heavy` | `client-heavy/run.mjs` | c-8 | 3 h |

The [registry](workloads/registry.mjs) supplies the group names; the sizes follow
the [dedicated host guide](workloads/CLOUD.md#dedicated-group-hosts) and its
[JSON API c-32 placement](workloads/CLOUD.md#json-api-c-32-placement-opt-in).
All default to `sfo2`; override with `--size` and `--region`. The wall limits
are launcher defaults, not measured durations. Each includes guest setup.

The script uploads committed files and a shallow Git directory so the native
runners see the real commit, not a synthetic commit. Use only source and runner
arguments you trust: the job runs as root on a disposable host. Arguments after
`--` go to the native runner. JSON API defaults to `--check-only` unless
`--receipts` is present; the runner can still refuse unaudited checks and return
nonzero. Mixed defaults to functional capture; its native `--measure` gates
are unchanged. Receipt files passed to either runner must already be in the
archived source, at a path readable on the host. Nothing makes an official
result or relaxes a native gate.

SSH is polled every 30 seconds; a disconnection during polling does not stop
the job. Results, the runner's own summary, `run.log` and `remote.json` land
under `bench/results-remote/`. A failure may leave only partial results or a
log; an unobserved exit has a null exit code. Ctrl-C requests cleanup, not
collection. Cleanup uses the exact droplet ID and checks for a 404. A killed
launcher or an unreachable provider can still leave a droplet behind: preview
`--cleanup --age-hours 24 --dry-run` to see the commands (it makes no API calls).
Without dry-run, cleanup deletes all matching tagged droplets older than the
cutoff, even if they are still running. Use a cutoff older than any active job.

Offline checks: `node --test bench/remote.test.mjs`.
