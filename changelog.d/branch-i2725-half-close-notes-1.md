- Clarified that `send_timeout(None)` leaves transport shutdown unbounded, and that `header_timeout` after an answer is noticed on a transport read, which an app holding an upload without reading it can defer.
  [#2725 Half-close follow-ups: an unreachable header-timeout arm, the look's invariant, and three doc and test notes](https://github.com/corten-run/corten/issues/2725)
