- A view's `fill` no longer reads the class list of a new row whose class switch is off and that
  has no `class` attribute, which makes rows a script adds cheaper; what the rows show is
  unchanged ([#3359](https://github.com/corten-run/corten/pull/3359)).
