# <a id="choice-header-opt-outs"></a>**An app can turn off the security headers and the default `Cache-Control`, app-wide and by name.**

[Back to the design index](../design.md#choices)

`Policy::without_security_headers` sends none of the lines [Choice 81](081-api-security-headers.md)
and the policy otherwise add (CSP, `X-Content-Type-Options`, `X-Frame-Options`,
`Referrer-Policy`, `Cross-Origin-Opener-Policy`, `Permissions-Policy`,
`Reporting-Endpoints`). Three things stay: HSTS under `hsts`, which names it; an `unstaged`
route's `nosniff` and `sandbox` lines, which the maintainer decided on 2026-12-11 stay with no
word to drop them ([Choice 28](028-fixed-stages.md)); and every check on requests.
`Policy::without_default_cache_control` sends an answer that says nothing of caching with no
`Cache-Control` instead of `private, no-cache`. An answer Corten knows is one visitor's (a
cookie set, the nonce, a drawn submit key, a caller read) or one it makes itself and never
shares (a refusal, a preflight, its own failure) is still private. Both are off by default and
apply to the whole app: no area, API or route can choose otherwise. Settings that only shape
the dropped lines are accepted and do nothing, and a debug build warns at startup about them.

The defaults stay because a browser that loads an answer as a page needs them. These are
for an app no browser loads as a page: a service other programs call, an app behind a proxy
that adds lines of its own, or a benchmark entry that should send only what its harness
requires. Each is a method named for what it removes, so a reader of the app's setup sees it
and a search finds it. Not chosen: a setting per area or route, which would let one part of
a browser-facing app quietly lose its protections, and a route has no word for either stage,
since going without them measured no saving ([Choice 28](028-fixed-stages.md)); a header filter
in the app's own middleware, which runs after the stages and so cannot skip the work, and is a
string list the compiler does not check.

With either set, the one pass that gives an answer its scope's lines leaves a visitor's
answer to the stages. Without the default `Cache-Control`, neither native-writer shortcut is
built: the API's places its run of lines by that line, and the document's run goes before
it. Without the security headers, they are built only where HSTS is kept with the default
line, and then carry that one line. On the HttpArena entry,
the baseline answer went from 318 to 141 bytes with no measurable change in throughput or CPU
per request: baseline, json-comp and async, three alternated rounds, every Welch 95% interval
of the difference spanning zero. The stripped build also carried an experiment's per-answer
timer check, so it was not slower even with that added.

Stands on: measured (the answer sizes and rounds above, in
[#3363 Let an app turn off the security headers and the default Cache-Control](https://github.com/corten-run/corten/pull/3363));
reasoned (RFC 9111 lets a shared cache store an answer with no `Cache-Control` to a request
with a cookie, so a visitor's answer must say `private` itself); value
([Good defaults, easy overrides](../../README.md#values): every default can be replaced in one line).

Revisit when: the security headers or the cache rule get a word, so a route can drop the stage
for itself ([Choice 28](028-fixed-stages.md)); or an app needs one of the dropped lines back
without the others.

Last checked: 2026-12-15, answer sizes and throughput rounds against `6ab6a7d699`.
