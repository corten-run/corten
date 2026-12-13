- A button built by a macro or factory in component children now gets the caller's
  `scope`. A single tag now returns a view holding the props and scope. For the
  props type itself, write `Label { text }` instead.
  [#3231 A button built by a macro or factory in component children takes the receiving component's scope](https://github.com/corten-run/corten/issues/3231)
