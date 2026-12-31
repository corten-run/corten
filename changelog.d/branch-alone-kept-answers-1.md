- An API served with no `App` (`Router::of`) can size or turn off the `Public` answers it keeps
  (`.kept_answers(bytes)`), drop one whose data changed elsewhere
  (`Alone::with_kept_invalidation`) and bound its compressed streams (`.compressed_streams(bytes)`),
  as an `App` can
  ([#3853 A router served with no App keeps Public answers in a fixed 32 MiB store that the program can neither size, turn off nor clear, where an App does each in one line](https://github.com/corten-run/corten/issues/3853)).
