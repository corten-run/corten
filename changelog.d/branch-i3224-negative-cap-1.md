- NumberField and inputs using stepped Bounds now stop native arrows at the last legal step when a browser would round a negative maximum up onto the next step, even without JavaScript.
  [#3224 Keep NumberField from stepping past a negative cap rounded toward zero](https://github.com/corten-run/corten/issues/3224)
