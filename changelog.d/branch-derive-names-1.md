- `#[derive(Fields)]`, `#[derive(UrlValue)]` and `#[derive(FromJson)]` compile where a type, constant or lifetime of the app's has
  a name the generated code used for its own, such as `const FIELDS: usize` in a field's `[u8; FIELDS]` or the lifetime of
  `struct Search<'k>`, and so does a script's `@typedef` of elements named `A0`
  ([#3780 Let a derived item use a type, constant or lifetime the macros had names for](https://github.com/corten-run/corten/pull/3780)).
