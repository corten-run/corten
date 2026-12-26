- Deployments of `corten-cluster` that share a NATS stream no longer apply each other's patches or drop
  each other's as duplicates once both run this release. An instance warns when one is for a feed it
  serves. Give each its own account, or its own `stream` and `subject_prefix`. Allow 152 bytes, not 135,
  beside the feed key in `MaxMsgSize`. Connect directly or through a session-mode pooler.
