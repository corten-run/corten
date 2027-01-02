# Standalone benchmarks on a remote host

From a checkout with Node, Git, tar, doctl, SSH and SCP:

```sh
git fetch origin
node bench/remote.mjs --group json-api --dry-run
node bench/remote.mjs --group fullstack-browser --ssh-key 123 -- --apps nextjs
node bench/remote.mjs --collect <output-dir>
node bench/remote.mjs --cleanup --age-hours 24 --dry-run
```

Omit `--dry-run` only when ready to incur DigitalOcean charges. The default is
the local `origin/main` ref and the doctl context named `default`. Use `--commit` to
select a different local commit and `--context` for a different account. Pass
`--ssh-key` (or set `DOCTL_SSH_KEY_ID`); otherwise the script requires exactly
one registered key. Its private key must already work with ordinary batch-mode
SSH (for example through your SSH agent). SSH trusts the first host key for the
new address and pins it for the rest of the run. Do not pass credentials as
runner arguments.

| Group | Entry under `bench/` | Default size | Wall limit |
| --- | --- | --- | --- |
| `json-api` | `json-api/run.mjs` (adds `--pace-api-warmup`, which paces HTTP-upstream warmups only, when the selected commit supports it) | c-32 | 12 h |
| `catalog-page` | `catalog/run.mjs` | c-32 | 12 h |
| `localized-marketplace` | `marketplace/run.mjs` | c-8 | 12 h |
| `fullstack-browser` | `fullstack-browser/run.mjs` | c-8 | 8 h |
| `mixed-production` | `mixed-production/run.mjs` | c-8 | 8 h |
| `hardening` | `hardening/run.mjs` | c-8 | 6 h |
| `live-delivery` | `live/run.mjs` | c-8 | 4 h |
| `recoverable-live` | `recoverable-live/run.mjs` | c-8 | 4 h |
| `client-heavy` | `client-heavy/run.mjs` | c-8 | 3 h |

The [registry](workloads/registry.mjs) supplies the group names. JSON API and
Catalog run on 32 dedicated vCPUs so the load generator, not Corten, has the
headroom: Corten's catalog fixture page saturated a 12-CPU k6 on one app CPU.
All default to `sfo2`; override with `--size` and `--region`. The wall limits
are launcher defaults, not measured durations. Each includes guest setup.
For Catalog commits predating `c32-generator-v1` support, pass `--size c-16`.

The script uploads committed files and a shallow Git directory so the native
runners see the real commit, not a synthetic commit. Use only source and runner
arguments you trust: the job runs as root on a disposable host. Arguments after
`--` go to the native runner. Every group runs its full comparison:
Mixed gets `--measure`, and Client Heavy uses the
`client-heavy-comparison-v1` profile.

Mixed pins the app to CPU 1, the upstream to CPUs 2–3, and the load generator
to CPUs 4–7. Use a host with at least eight vCPUs. Marketplace runs as one
complete group; the remote launcher does not take `--part`.

After an unfinished status poll, the launcher waits 30 seconds before trying
again. A 20-second timeout stops the direct SSH client, but a custom proxy
helper can keep a pipe open and delay return. SSH and SCP do not reuse shared
connections. After cloud-init the
guest reloads SSH with keepalives so it can close connections whose clients
stop responding. This applies to connections accepted after the reload, not
to those already open during startup. Before installing Docker, Fullstack Browser,
Recoverable Live and Client Heavy hosts set
`net.ipv6.conf.default.disable_ipv6=1`, so container network interfaces get no
IPv6 link-local address. Removing a container deletes its address, and Chromium
can treat that as a network change and abort requests in flight about two
seconds later, which failed Rails initial loads ([#3202](https://github.com/corten-run/corten/issues/3202)). The host's
existing interfaces keep IPv6. The launcher sends the start command up to six
times while the SSH connection fails or takes more than 20 seconds. The guest
runs the job at most once. If no start is acknowledged, or the job died before a
repeat arrived, the launcher deletes the droplet; in the first case the job may
have started there. A disconnection during polling does not
stop the job. The host packs its results into one archive, which is copied
back and unpacked under `bench/results-remote/` with `run.log` and `remote.json`.
A failed copy is retried once. If the launcher still cannot download or unpack
the results after dispatch, it exits non-zero and prints the exact
`node bench/remote.mjs --collect <output-dir>` command. It leaves the droplet
running (and billable) and keeps the receipt and any downloaded archive.

If the launcher dies after dispatching the job, pass its directory under
`bench/results-remote/` to `--collect` once the old launcher is no longer running.
Keep the directory's `remote.json` and `.upload/`: the receipt saves the exact
droplet ID and doctl context at creation and records the public IP once known.
Collection checks the saved ID, name and IP against the provider and reuses the
saved SSH host key. It never starts a job. It polls up to the original deadline
and checks once even if that deadline has already passed, so a finished host
can still be collected. After copying the log and results and saving the
receipt, it deletes the exact droplet and confirms its absence. If it cannot
read a terminal status or copy the files, it leaves the host for another try
or manual recovery.
If the droplet is already gone, collection removes `.upload/` and returns the
saved exit code when the results were unpacked. Otherwise it reports the lost
results and exits non-zero.

`remote.json` records the runner's exit code.
[Fullstack Browser](fullstack-browser/README.md) exits zero only for a full
pass. Its `summary.json` lists the outcome of each case. A failure may leave only partial results or a
log; an unobserved exit has a null exit code. On the launcher, Ctrl-C requests cleanup, not
collection. If create is not acknowledged, the launcher checks the exact name
for three minutes and deletes every match it finds. Cleanup retries DELETE by
exact ID until GET returns an exact-ID 404 or the deadline passes. If the list
stays unavailable or deletion cannot be verified, use the printed command with
the same doctl context to check by hand. If the launcher died before it saved
the ID or started the job, collection may not be possible. For unattended
droplets that cannot be collected, preview
`--cleanup --age-hours 24 --dry-run` to see the commands (it makes no API calls).
Without dry-run, cleanup deletes all matching tagged droplets older than the
cutoff, even if they are still running. Use a cutoff older than any active job.

Offline checks: `node --test bench/remote.test.mjs`.
