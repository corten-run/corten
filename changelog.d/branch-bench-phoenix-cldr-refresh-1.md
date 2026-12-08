- The Phoenix item-page benchmark app now locks `ex_cldr` 2.47.6 for new builds. Saved comparisons keep their recorded versions.
  [#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384)
