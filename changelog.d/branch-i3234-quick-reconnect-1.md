- `subscribe()` retries a dropped live feed immediately, then spreads later retries if the outage continues.
  [#3234 Corten's live feed still recovers from a disconnect 3 to 6 times slower than Leptos because its quick reconnect waits 20 to 80 ms](https://github.com/corten-run/corten/issues/3234)
