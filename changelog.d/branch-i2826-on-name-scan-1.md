- Document, Corten and dashed handlers now count like `on:click`. Previously missed `scope` calls now give the same E0080 for a rootless owner. Use direct `js::name(..)` calls.
  Nested definitions and quotes count too. [#3220 A handler quoted inside another macro counts toward a component's root](https://github.com/corten-run/corten/issues/3220)
  [#3218 Give document, Corten and dashed on: handlers the same component root as on:click](https://github.com/corten-run/corten/pull/3218)
