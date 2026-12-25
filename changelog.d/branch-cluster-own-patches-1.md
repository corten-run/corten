- Deployments of `corten-cluster` that share a NATS stream no longer apply each other's patches or drop
  each other's as duplicates, and they log a warning. This starts once both deployments run this
  release. Give each its own account, or its own `stream` and `subject_prefix`. Allow 152 bytes, not
  135, beside the feed key in a stream's `MaxMsgSize`.
