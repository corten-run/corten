- Deployments of `corten-cluster` that share a NATS stream no longer apply each other's patches or drop
  each other's as duplicates, and they log a warning. Give each deployment its own account, or its own
  `stream` and `subject_prefix`. Allow 183 bytes, not 135, beside the feed key in a stream's `MaxMsgSize`.