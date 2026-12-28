- `corten::feed::Limiter::new(0)`, which refuses every stream, no longer keeps an entry for each key it refused,
  so refusals no longer grow its memory.
