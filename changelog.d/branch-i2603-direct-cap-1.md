- The deployment guide shows how to size `App::max_connections` for direct deployments
  and leave room for ordinary requests alongside long-lived streams. [#2603 Decide whether serve caps connections by default: slow readers and undeadlined bodies are bounded only by max_connections](https://github.com/corten-run/corten/issues/2603).
