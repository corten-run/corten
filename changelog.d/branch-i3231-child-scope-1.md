- A shared handler in markup a macro, function or closure builds in a component's children
  now gets the caller's `scope`, just like an inline handler. A single component tag
  now returns a view holding its props and scope. Where a concrete props type is
  required, use the struct literal (for example, `Label { text }`) instead.
  [#3231 A button built by a macro or factory in component children takes the receiving component's scope](https://github.com/corten-run/corten/issues/3231)
