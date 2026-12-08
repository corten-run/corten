- With `App::own_http1(true)`, ordinary pipelined GETs take fewer server instructions; responses and protocol-switch checks are unchanged.
  [#2557 Sixteen pipelined GETs cost about 1.2% more cycles on Corten's own connection since protocol switches moved there: win it back](https://github.com/corten-run/corten/issues/2557)
