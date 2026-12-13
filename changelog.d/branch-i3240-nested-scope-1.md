- In a handler callback, a button built with `html!` now takes the same `scope` as one built by a helper. The handler supplied to the child still targets the caller, as does one that another macro passes into the button.
  [#3240 A nested html! inside a closure handler prop binds its scope keyword to the supplier](https://github.com/corten-run/corten/issues/3240)
