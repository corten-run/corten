# <a id="choice-modules-by-url"></a>**Scripts import Corten's modules by URL; a page has no import map.**

[Back to the design index](../design.md#choices)

A script imports `corten`, `corten/views`, `corten/events`, `corten/keys` and `corten/read` by
name, as the guides and the generated types write them, and Corten serves it with each of
those names replaced by the module's URL: the runtime's own versioned URL, and the others
relative to the script, since the assets' version is in its URL already. `App` does it once
at startup for every module it serves (the components' scripts and any `.js` or `.mjs` in the
static directory; one at the top names its neighbours `./`), and `script::link` does it for an
app that builds its files another way. Only a specifier written as a string after `from`,
`import` or `import(` is a name to replace; one a script computes is not, and fails in the
browser as a bare name does, so `App` warns at startup about a served module that still names
one in a string. A page then has no inline script of Corten's unless the app's policy lets
scripts load from another host: such a page carries one, the `default` Trusted Types policy
that checks those URLs, allowed by its hash.

The standard for naming modules this way is the import map (HTML, `<script type="importmap">`),
which pages carried until this Choice. It does not fit because a browser reads an import map
only inline: a map with `src` is not supported, so the map is an inline script, which a
Content Security Policy refuses unless the policy names its hash or a nonce. Corten's own
policy named the hash, so its pages passed it, but a stricter policy set outside the app
(`script-src 'self'`, a proxy's or a host's, or a benchmark's: js-framework-benchmark's
`default-src 'self'` refused every Corten page) did not, and the hash tied the policy to the
runtime's version. What leaves Corten is still standard: a script with relative and
absolute module URLs, which every browser resolves with no map. Nothing reads a format of
Corten's own ([Rule 10](../design.md#rule-standard-formats)).

What it costs: instructions counted, cycle reading pending; it saves bytes and counted work.
Every answer that carries the app's policy loses the hash from `script-src` (54 bytes), and a
page loses the map as well (89 bytes for a map naming only the runtime, so 143 an uncompressed
page and 86 a zstd one), which a page no longer writes or compresses: 80 instructions fewer an
uncompressed page and 3,123 fewer (1.5%) a zstd one. A script that imports a module carries its
URL in place of its name, a few bytes more in a file the browser caches for a release. Startup
links each module's text once for each build of the runtime and reads its imports once more
([Choice 87](087-runtime-per-page.md) measures those passes with card-market's startup). A
served script differs from its source where it names a module: a debugger shows the URL where
the source has the name. Code Corten does not serve as an asset (a layout's inline script under
a nonce, JavaScript a handler or a relay answers, a console's) is not linked and cannot import
`corten` by name; it imports the runtime's URL, `corten::runtime_path()`. Corten's other modules
(`corten/keys`, `corten/read`) have no public URL for such code: it imports them through a
served script. A deploy that changes the runtime changes its URL (a hash of its content), and
each version's scripts name its own. A page that imports a script late (an upload field's
module, a component a live fragment or a patch brings) from a server of the other version,
during a rolling deploy or, for a page the old version drew, any time after it, gets a script
that names the other runtime: the page loads it beside its own, or gets a 404 when a server of
its own version answers that URL, which serves only its own runtime. The map had kept a page on
its own runtime. The first runtime puts its exports in a slot on `globalThis`
(`Symbol.for("corten.runtime")`, `{ exports }`), and one that finds it set, or finds
`<corten-live>` defined (a runtime from before the slot), adds no listener, policy or element,
so the page's events are handled once. Its exports hand each call to the first's of the same
name: `keep()`, `subscribe()`, `patch()` and `patchRoots()` act on the page's runtime and its
state, and `ready` is the page's. Beside a runtime from before the slot, which has no exports to
hand to, or one without that export (another build), a call throws an error that asks for a
reload and `ready` rejects with it; the deploy that ships this Choice is that case for every
page drawn before it. The slot and the hand-over cost the runtime 716 bytes minified, 287
gzipped and 243 with Brotli 11 (49,402 to 50,118 bytes, 17,970 to 18,257 and 16,240 to 16,483,
measured). A navigation meets the new shell key and loads the whole page, which ends it, and a
deploy that leaves the runtime as it was changes no URL of it (`assets.rs`, the module's
documentation). The pages' shared state, which every page render reads, loses the map's string:
`size_of` 472 bytes to 448 on 64-bit, with the default features and with all of them.

Not chosen: keeping the map and naming its hash (the policy outside the app still refuses it); a
nonce on the map (it makes every page's policy differ, so a cached page's would not match, and a
policy set outside the app still has no nonce); bundling each script with the runtime (each
script would carry its own copy, where now every page shares one cached runtime); serving the
runtime under the assets' version, linked like the other modules (a late import would resolve to
the page's own runtime, already loaded, but every deploy that changes any asset would change the
runtime's URL, so browsers would download it again each release, and a new script answered at an
old URL would import from the old runtime exports it may not have, which fails the import).

Stands on: measured (the Request Cost probe's answers on `248c6e9059` and `efa731f169`: of
114, 33 shrink, by 54 bytes, 86 or 143, and the pages differ in nothing else but their build
markers; the hosted Request Cost plan on the same two, under callgrind, three windows a side:
`page` 28,525 to 28,445 instructions a request, `page-browser` 209,265 to 206,142, 80 of 109
cases down, none up by more than 0.15% and no allocations up; `size_of` of the pages' shared
state on `248c6e9059` and `b1ac15a843`, on x86-64 Linux: 472 bytes and 448; js-framework-benchmark's CSP check, in Chrome
159.0.8154.58 on 2026-12-15: the keyed Corten entry served this way loads, adds 1,000 rows and
reports no violation, and the same entry with the import map reports one and adds none);
platform (browsers
resolve a relative or absolute module URL without a map; an import map with `src` is not
supported); reasoned (only a string after `from`, `import` or `import(` names a module, which
the scanner tells from a string, a comment, a template or a regular expression); value
(a strict `script-src 'self'` passes for an app that loads no script from another host, Values
1 and 2; no new format, [Rule 10](../design.md#rule-standard-formats)).

Revisit when: browsers load an external import map (`<script type="importmap" src>`), or a
header can carry one, so a map is no inline script; then the standard fits again.

Last checked: 2026-12-15, at `2c9feb1f82`, the watchlist's smoke in Chromium, Firefox and
WebKit, a module at the top of its static directory included, and at `b1ac15a843` (the same
server code) card-market's and ui-gallery's, all with no import map; 2026-12-15, at
`9b6eeb59f7`, every example's again, the watchlist's with a second runtime on the page, which
does nothing.
