- When a browser rounds a negative maximum up to the next step, NumberField and stepped Bounds now put that step out of range if a native maximum fits between steps. Other spellings of the last legal value stay in range.
  [#3224 Keep NumberField from stepping past a negative cap rounded toward zero](https://github.com/corten-run/corten/issues/3224)
