- A `serde_json::Value`, `Map` or `Number` answered as `Json` sizes its buffer from what values of its kind wrote before on the same thread, as a derived type does, instead of starting at 128 bytes and growing.
  [#3429 Size a serde_json value's JSON buffer as a derived type's](https://github.com/corten-run/corten/pull/3429)
