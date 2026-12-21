- `Ui::view` panics on an origin `Ui::loads` refuses, an SVG `href` or an escaped `url(`.
  [#3538 Ui::view checks the app's origin with its own parser, so a plain-HTTP public origin or a port past 65535 starts, and the view's links then open over HTTP or throw](https://github.com/corten-run/corten/issues/3538),
  [#3539 A view's startup refusal misses SVG image loads and an escaped url( in its stylesheet, so a view whose images its own policy blocks still starts](https://github.com/corten-run/corten/issues/3539)
