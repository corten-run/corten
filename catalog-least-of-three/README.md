# The catalog count read from the least of three loads

Evidence for [#3221 Read the catalog count from the least of three loads](https://github.com/corten-run/corten/pull/3221),
which answers [#2150 The catalog count reads json a miss for an image against itself (bound +9.85%), so it cannot hold or clear a pull request](https://github.com/corten-run/corten/issues/2150)
and reopens design Choice 72. This commit's parent is `25cc2268ca`, the kit and image the A/A
below ran at. Run each script from the repository's root at this commit, with Node 22 or later.

## The one-load count it starts from

`3013-report.json` is the `report.json` of the catalog count taken for
[#3013 Write compiled security fields directly for private buffered API answers](https://github.com/corten-run/corten/pull/3013):
248 invocations of one load each, 30 recorded pairs a target, on one c-16 host (a Xeon Platinum
8168), the kit at `8acda93d09`.

```sh
node catalog-least-of-three/resample.mjs catalog-least-of-three/3013-report.json 20000 2150 > resample.json
```

prints `resample.json` (about ten minutes). Its `measured` part reads that count's loads as they
were: the slow loads against each image's median, the largest (+50.0% and +61.0% above their
image's median, +49.5% and +59.5% above the target's pooled median), Pearson r of kernel with
user cycles, and the `page` pairs past +4.33% with a slow `head` load against a `base` one not
slow (10 of 11). `binomial` is worked out, not resampled. Everything else is an estimate:
simulated runs drawing that count's loads independently, each cell from its own stream of the
seed (2150), so a cell's figures do not depend on the others. Not re-read here: the
instructions per cycle, the clock rates, and the slow share after a slow load, which need the
count's per-load k6 summaries and its run order.

## The A/A of the new reading

`aa-report.json` and `aa-invocations.jsonl` are the `report.json` and ledger of one A/A of the
least-of-three reading: kit and image at `25cc2268ca`, the image against itself under a second
image ID, so both of the run's comparisons were A/As, 16 pairs a target, 136 invocations, on
one c-16 host (a Xeon Platinum 8280).

```sh
node catalog-least-of-three/aa.mjs catalog-least-of-three/aa-report.json catalog-least-of-three/aa-invocations.jsonl > aa.json
```

prints `aa.json`: each comparison's bounds read from the least, the first and the median load,
each side's slow loads and slow invocations, the change's slow-load split against its A/A's,
where each invocation's least fell, and the invocations' times.

## Kept privately

The runs' archives and the files not kept here, which name the hosts they ran on, are kept
privately; their SHA-256s:

| file | SHA-256 |
| --- | --- |
| the A/A run's archive, `evidence.tgz` | 0cf5617a65a007593d3c95867ed37fa7c4f404b10e9a96749db434942075aaef |
| the A/A's `run.json` | 00b51e448e57716219955267ddcbfb065271504259dd8b9d75df520aa4cd7475 |
| the A/A's `invocations.jsonl` (here as `aa-invocations.jsonl`) | d5d203a0308e991adc6d1726b8d7e3b57a119b373bbc59a9b86f0db5730a1322 |
| the A/A's `report.json` (here as `aa-report.json`) | 1c7ec539de3c54461e9a86ac2aed03b5a85140cfc2ea5d88a0aa46d178ecc76c |
| #3013's count archive, `evidence.tgz` | 66d349dcdba94ba089294d1dc3e966b38060d8a211d4bab4d781231284c48bce |
| #3013's count's `run.json` | 0ce44d495203d9288da63842b9c5e9df369eab6e7f37b422782549d1f1e72594 |
| #3013's count's `invocations.jsonl` | f944502315de14a1d0c75d4816076d92c5b63801a25814dae769476745c3003f |
| #3013's count's `report.json` (here as `3013-report.json`) | 8f16fe37cfc873a13fe426327b6bebf7d6faec4c00dd8da857640b7b0e32269a |

`SHA256SUMS` lists the files here.
