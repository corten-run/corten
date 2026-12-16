- A CSP source outside visible ASCII, such as `https://bücher.example`, now stops the app at startup with a message naming it and asking for punycode (`xn--bcher-kva.example`), instead of a later panic that blamed no source.
  [#3399 A non-ASCII CSP source passes security::checked and then panics with a misleading message under http 1.6.0](https://github.com/corten-run/corten/issues/3399)
