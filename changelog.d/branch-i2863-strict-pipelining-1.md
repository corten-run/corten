- Set [`App::strict_pipelining(true)`](docs/guide/app.md#cortens-own-connection) to make Corten's own HTTP/1 connection write and flush each final answer before it starts the next pipelined request. Batching stays on by default.
  See [#2863 Let an app finish and flush each answer before Corten's own connection begins the next pipelined request](https://github.com/corten-run/corten/issues/2863).
