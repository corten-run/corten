- Catalog Page now rejects CPU pins outside the host and requires at least one logical CPU per upstream worker before starting a run.
  [#3289 Catalog Page accepts an upstream CPU pin narrower than its two workers, so a saturated upstream passes the headroom check](https://github.com/corten-run/corten/issues/3289)
