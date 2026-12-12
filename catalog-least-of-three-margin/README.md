# The margin of the catalog count's slow-load rule

Evidence for [#3221 Read the catalog count from the least of three loads](https://github.com/corten-run/corten/pull/3221).
A count goes to the maintainer when its change's slow loads, `head` less `base`, exceed its own
A/A's by more than 2.5 sqrt(pairs) loads, rounded up (10 at 16 pairs, 14 at 30, 25 at 100).
This commit's parent is the commit of `evidence/catalog-least-of-three`, whose
`catalog-least-of-three/3013-report.json` (the one-load count of #3013, 248 invocations on one
c-16 host, a Xeon Platinum 8168) is the script's input. Run it from the repository's root at
this commit, with Node 22 or later (about three minutes):

```sh
node catalog-least-of-three-margin/margin.mjs catalog-least-of-three/3013-report.json 20000 2150 > margin.json
```

It draws loads as `catalog-least-of-three/resample.mjs` does, independently, from each target's
own loads or at a set slow share from 20% to 80%, seed 2150, 20,000 runs a cell. `margin.json`
gives, at 16, 30 and 100 pairs, the percentiles of the excess (the change's slow-load
difference less the A/A's) with no change, the least whole margin that keeps each cell at or
under 5%, and, at the chosen margin, how often a run is referred with no change and with the
head's slow share 10 or 20 points higher. Every figure is an estimate from one host's loads, not
a measurement.

`SHA256SUMS` lists the files here.
