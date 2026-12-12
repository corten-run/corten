- Browser subscriptions retry a dropped live feed promptly from its last cursor. An unavailable
  feed still backs off between attempts. [#3096 Corten's live feed waits about 1 s before its first reconnect, where every other Recoverable Live adapter recovers in 11 to 82 ms](https://github.com/corten-run/corten/issues/3096)
