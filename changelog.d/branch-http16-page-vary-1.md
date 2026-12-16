- Ordinary page responses now put their `Vary` names on one line where possible. Read the
  comma-separated names across all lines, not one name per line.
  [#3401 Under http 1.6.0 a page answer allocates once more, and range, switch and JSON answers cost up to 1.3% more instructions](https://github.com/corten-run/corten/issues/3401)
