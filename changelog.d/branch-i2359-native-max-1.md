- A stepped `f32` input can submit its inclusive maximum even when the grid spelling is above the float's shortest decimal. Plain inputs and `NumberField` use the same native hint; the handler's bounds do not change.
  [#2359 A stepped f32 field's native maximum rejects a decimal grid point the server accepts as its inclusive maximum](https://github.com/corten-run/corten/issues/2359).
