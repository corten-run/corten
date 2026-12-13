- **Breaking:** For scoped handlers, use `on:`, not casts. Give a separate part's owner a ref or `keep`. Keep scoped views typed; use sized renderers or `&dyn Render` for independent views.
  For rootless `Arg` and `Bind` impls add `type Scope = ();` and `type Demand = ();` respectively.
  [#3230 Decide component roots from the handlers a component renders](https://github.com/corten-run/corten/pull/3230)
