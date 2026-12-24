- A caller can depend on its route's address: `Params::<url::Team>::of(parts)` in
  `Identify` reads `{team}` on `/t/{team}` and every route under it. `Refused::not_found()` answers a
  private team as a missing one, a 404
  ([#3633 A caller cannot read its route's address through a type, and a refusal cannot say "not found"](https://github.com/corten-run/corten/issues/3633)).
