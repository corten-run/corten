- Number fields keep ordinary decimal steps based on a finer minimum, so a half-size field
  stepping by one can display and submit `1.5` rather than rounding it to `2`.
  ([#2311 A NumberField whose min has more decimals than its step draws and steps values off their step, so the form cannot be sent (min 0.5, step 1: 1.5 becomes 2)](https://github.com/corten-run/corten/issues/2311))
