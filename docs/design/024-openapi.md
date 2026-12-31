# <a id="choice-openapi"></a>**An API's routes are described as an OpenAPI 3.1 document, with one extension for what it cannot say.**

[Back to the design index](../design.md#choices)

OpenAPI is the standard other services, gateways and client generators read, and
its 3.1 schemas are JSON Schema, which Corten already generates for JSON types; a failure is
RFC 9457 Problem Details, and a credential a security scheme. A path or query parameter that does
not fit is a 400, as the address is no request the route can read, where a well-formed body that
does not fit is a 422; both name what was refused in the document's `fields`. Of a parameter
Corten's own words there say what was expected and leave out the value, which the client has in the
address it sent; what an app's own type says it expects is the app's. An answer a middleware writes
over the refusal has no `fields`. A `#[route(prefix = ..)]` family (`dim.<key>=<value>`) has no OpenAPI form: a query parameter has one fixed name, and
`style: deepObject` writes `dim[key]=`, which the route does not read. So the operation names
the prefixes in `x-corten-query-prefixes`, an extension field OpenAPI reserves `x-` names for
and tools ignore, rather than describing them as something else or leaving them out
([#954 API routes have no OpenAPI document, though Corten already generates JSON Schema for their input and answer types](https://github.com/corten-run/corten/issues/954)).

Stands on: bet (the tools that read Corten's documents read 3.1 and not yet 3.2); platform
(OpenAPI 3.1 has no form for a family of query parameters named by a prefix); value (OpenAPI is
the standard other services, gateways and generators read, Values 2).

Revisit when: the tools read OpenAPI 3.2, whose `in: querystring` describes the whole query
string as one schema, where `patternProperties` could name the prefixes. 3.2 allows no
`in: query` parameter beside it, so every query parameter of such a route would move into that
schema.

Last checked: 2026-11-06, OpenAPI 3.1.1, which the document declares, as written at `93a16d2b`;
2026-11-06, OpenAPI 3.2.0's `in: querystring`, as written at `92df8899`.
