- Corten's HTTP/1.1 server no longer allocates a closing future when it finds a client's reset while reading the next request's head. It still offers any queued answers once without waiting.
  [#2835 Corten serves HttpArena's baseline at 72% of hyper's rate and limited-conn at 62%, at about 1.6 times its CPU a request](https://github.com/corten-run/corten/issues/2835)
