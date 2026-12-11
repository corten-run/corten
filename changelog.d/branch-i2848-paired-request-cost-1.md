- Request Cost collects kept and turnover readings in parallel, still pairing base and head
  on the same CPU for each row. One required verdict checks both parts and keeps the existing
  thresholds. [#2848 Request Cost can spend its 36-minute budget before counting every allocation row](https://github.com/corten-run/corten/issues/2848)
