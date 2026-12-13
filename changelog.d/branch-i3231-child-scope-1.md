- **Breaking:** A single component tag now keeps the caller's scope in a view.
  For `fn label() -> Label<'static>` (E0308), return `impl Render` instead or build
  `Label { text }` directly. Borrow a view as `&dyn Render`, not `&Label`.
  [#3231 A button built by a macro or factory in component children takes the receiving component's scope](https://github.com/corten-run/corten/issues/3231)
