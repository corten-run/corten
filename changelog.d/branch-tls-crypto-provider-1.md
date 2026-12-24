- The guides show how to choose rustls's cryptography where an app builds both `ring` and
  `aws_lc_rs`: without it, `corten-cluster` over TLS, or the old client certificate sample,
  panics at start. That sample no longer makes calls rustls deprecates
  ([#3682 Name rustls's crypto provider in the TLS guides, so an app that builds two does not panic](https://github.com/corten-run/corten/pull/3682)).
