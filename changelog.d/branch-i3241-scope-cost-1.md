- A view rendered in the scope where it was built skips a redundant scope change.
  Moving the view under another component still preserves its original owner.
  [#3241 Win back the render cost of keeping each view's construction scope](https://github.com/corten-run/corten/issues/3241)
