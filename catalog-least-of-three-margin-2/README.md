# The margin of the catalog count's slow-load rule, without the A/A

Evidence for [#3221 Read the catalog count from the least of three loads](https://github.com/corten-run/corten/pull/3221).
A count goes to the maintainer when its change's slow loads, `head` less `base`, are more than
1.75 sqrt(pairs) loads, rounded up (7 at 16 pairs, 10 at 30, 18 at 100). The A/A takes no part:
with no change its difference centres on 0 as the change's does, so subtracting it, as the
margin under `evidence/catalog-least-of-three-margin` did, only adds its spread. That tag is
this commit's parent, and its parent's `catalog-least-of-three/3013-report.json` (the one-load
count of #3013, 248 invocations on one c-16 host, a Xeon Platinum 8168) is the script's input.
Run it from the repository's root at this commit, with Node 22 or later (about two minutes):

```sh
node catalog-least-of-three-margin-2/margin.mjs catalog-least-of-three/3013-report.json 20000 2150 > margin.json
```

It draws loads as `catalog-least-of-three/resample.mjs` does, independently, from each target's
own loads or at a set slow share from 20% to 80%, seed 2150, 20,000 runs a cell, at 16, 30 and
100 pairs only. `margin.json` gives each target's own share of slow loads (20.0% `page`, 27.5%
`json`), and, at each pair count, the percentiles of the change's slow-load difference with no
change, the least whole margin that keeps each cell at or under 5%, and, at the chosen margin,
how often a run is referred with no change and with the head's slow share 10 or 20 points
higher: from each target's own share for its own loads, and from the set share otherwise. Every
figure is an estimate from one host's loads, not a measurement.

`SHA256SUMS` lists the files here.
