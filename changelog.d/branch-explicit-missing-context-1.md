- **Breaking:** Rebuilding a request without extensions now causes 500s for `Req`, `Signal`, body, address and zone readers;
  `Nonce` rejects under `App::api`. `Req`, `Signal`, `Nonce` and `Option<ClientIp>` now reject with `Response`, `Body` with
  `BodyRejection`; `ClientIp::of` returns `Result`. Use `app.test()`. [#3047 Design a typed router that is safe to serve without App](https://github.com/corten-run/corten/issues/3047)
