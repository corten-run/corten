- The guides show how to choose rustls's cryptography where an app builds both `ring` and
  `aws_lc_rs`: without it, `corten-cluster` over TLS, or the old client certificate sample,
  panics at start. That sample no longer makes calls rustls deprecates
  ([nats.rs #1705 TLS connect panics when ring and aws-lc-rs are both built and no default provider is installed](https://github.com/nats-io/nats.rs/issues/1705)).
