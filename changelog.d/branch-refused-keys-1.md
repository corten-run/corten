- `corten::feed::Limiter::new(0)`, which refuses every stream, no longer keeps an entry for each key it refused,
  so refusals no longer grow its memory
  ([#3791 Keep no entry for a key that a limiter of 0 refused](https://github.com/corten-run/corten/pull/3791)).
