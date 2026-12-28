- `#[derive(Fields)]`, `#[derive(UrlValue)]`, `#[derive(FromJson)]` and `#[derive(ToJson)]` compile where a type, module, constant
  or lifetime of the app's has a name the generated code used, such as `const FIELDS` in a field's `[u8; FIELDS]` or the
  lifetime of `struct Search<'k>`, and so does a script's `@typedef` named `A0`
  ([#3780 Let a derived item use a type, constant or lifetime the macros had names for](https://github.com/corten-run/corten/pull/3780)).
