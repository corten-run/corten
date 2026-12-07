- Static files reuse the selected validator on a `304` rather than rebuilding it each time, and
  identity revalidation through middleware no longer needs a separate request extension.
  [Recover static revalidation costs](https://github.com/corten-run/corten/issues/2858).
