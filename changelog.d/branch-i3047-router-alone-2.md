- A `Router::of` reads no `HOSTS`, `PROXIES` or `CORTEN_DEV`. `Policy::from_env()` is the default policy
  with the hosts in `HOSTS` and the proxies in `PROXIES`; an `App` still adds them by itself
  ([#3047 Serve a typed router without App: Router::of(policy)](https://github.com/corten-run/corten/issues/3047)).
