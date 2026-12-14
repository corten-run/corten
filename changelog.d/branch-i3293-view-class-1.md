- A view can switch a scoped class with `class={selected.then_some(Selected)}` or a fixed outside class with `selected.then_some("danger")`. Assign `row.selected` in the handler.
  [#3293 A view cannot bind class to a parameter, so a js-framework-benchmark entry sets the selected row's class by hand and earns the manual-DOM note](https://github.com/corten-run/corten/issues/3293).
