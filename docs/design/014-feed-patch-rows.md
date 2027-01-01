# <a id="choice-feed-patch-rows"></a>**A feed patch is keyed `upsert` and `remove` of whole rows, not JSON Patch or Merge Patch.**

[Back to the design index](../design.md#choices)

A feed is a set of rows by id, and each write replaces rows or removes them. JSON Patch
(RFC 6902) could say the same over an object keyed by id (`add` at `/<id>` replaces a row,
`remove` removes it), but only as a subset: a client given JSON Patch is expected to take any
path, `test`, `move` and `copy`, and ids would need JSON Pointer escaping (`~0`, `~1`), so a
subscriber either carries a whole JSON Patch engine for two operations or rejects valid JSON
Patch. Merge Patch (RFC 7396) merges a value into the old one field by field, so a row cannot
be replaced whole, and its `null` means "delete", so a field cannot be null. Keyed whole rows
are one encoding every subscriber applies the same way, in one pass, and `corten-protocol`
holds it so native and agent clients do not write their own diffing
([architecture](../architecture.md#rules-that-keep-surfaces-from-drifting), its rule 5). A feed would
move to JSON Patch if subscribers needed to apply it with a stock JSON Patch library: each
change as `add` or `remove` at `/<id>`, with the same sequence numbers and resume.

Stands on: bet (subscribers apply feeds through `corten-protocol`, not a stock JSON Patch
library); reasoned (Corten would use only a subset of JSON Patch, and Merge Patch cannot replace
a row whole or keep a null).

Revisit when: a subscriber needs to apply a feed with a stock JSON Patch library; each change
then becomes `add` or `remove` at `/<id>`, with the same sequence numbers and resume.

Last checked: 2026-10-30, the subset of JSON Patch the feed uses, as written at `3600d5c2`, and
not checked since.
