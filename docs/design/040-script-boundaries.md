# <a id="choice-script-boundaries"></a>**What a script reads from outside the checker is `unknown` and checked where it enters, as much as the reader needs; a feed's rows are trusted as the server's.**

[Back to the design index](../design.md#choices)

`tsc`
checks values whose making it saw, and JSDoc types are erased at run time, so a value parsed
or read from outside (`JSON.parse`, `res.json()`, storage, another window) is whatever it
is, whatever its annotation says. Each place the runtime reads one was sorted by who made the
value. A feed's snapshot and patches are the server's, written by `corten-protocol`, but the
runtime reading them may not be the one that server ships: a tab left open across a deploy
keeps the runtime it loaded (its URL is versioned), and a `FeedUrl` can name a route that
answers other JSON. Their envelope is checked (`crates/corten/js/feed.js`: a snapshot's
`epoch`, `seq` and `rows`; a patch's `seq` and each change's `op`, `id` and an
upsert's `value`). A bad snapshot is a failed one (logged, fetched again after the backoff a
failure gets); a bad patch, whose write is lost, closes the stream and loads the snapshot
again after a backoff that doubles while the next stream's patches are bad too, so a server
that only sends bad patches is asked again every 30 s once the backoff tops out. Before, a
snapshot of another shape reached the script's `snapshot` with no rows (and, unless that
threw, the stream was asked to resume from `undefined-undefined`); a patch whose changes were
of another shape moved `seq` on before the script's `patch` threw on them, so its write was
lost for good; and a patch that was not
JSON threw in the listener, its write missed until the next patch showed the gap. That is
correctness, first in the order, against 129 bytes every page pays (measured below). An HTTP error or a body that is not JSON was already a failed
snapshot, and `EventSource` closes a stream that is not `text/event-stream`, so a proxy's
error page never reaches either check. The rows are not checked: `Row` is the server's own
type, the checker holds the script to it, and checking it in the browser would need a
runtime schema the browser does not have (the Rust client, `corten_protocol::Replica`,
deserializes rows with the type, since there it has one). A notice the runtime kept in
`sessionStorage` for a full reload is checked field by field, since storage outlives a
version of the runtime. Trusted, as the server's or the runtime's own: `data-on` arguments
(the server writes them into the document the runtime runs in, in the format `wire.json`
tests both sides against, and markup that could write others could run its own script),
which `JSON.parse` gives as an unchecked `any` into the argument's type, and the
`corten:module` event each served module dispatches, which the runtime takes only from the
module its page's own script tag loaded. Explicit `any` was removed from the runtime, the
kit, the template and the examples (26 uses): where the DOM library has no type for an API
(a service worker's global, `navigator.connection`) they declare the part
they use and cast once where the value enters. TypeScript 7.0.2's DOM library now declares
the Navigation API, so the former `navigation.d.ts` is removed: only `NavigateEvent.info`
is narrowed to the runtime's own symbol-keyed `Info` at the listener boundary. The shared
`RuntimeNavigateEvent` typedef also types `startedBy`, so its separately annotated event
cannot restore the DOM's unchecked `info`. `scripts/checks/navigation-types.test.mjs` compiles
misspelled source-property reads inside both functions in memory and requires TS2339,
without exporting the runtime's private symbol keys for a fixture. The DOM's
`NavigationResult` dictionary has optional fields; `go` asserts both returned promises,
which `navigate()` always supplies. These are type-only changes, with the same minified
runtime. A form's
property read past a shadowing control is typed by its name (`HTMLFormElement[K]`); a
format's function is `(value: never) => string`, its branches typed. Typing the Navigation
API's `info` found a read the checker had not seen: the place a `data-keep-place`
navigation returns to was read when it could be `null`, kept safe only by the element
lookup before it, now checked. `scripts/checks/escapes.mjs` (in `npm run check`) reads those
files with TypeScript's parser and fails on an `any` (or JSDoc's `*` or `?`) in a JSDoc type
or a declaration file, and on a `@ts-ignore`, `@ts-nocheck` or `@ts-expect-error` comment,
which belong to the typing fixtures. An implicit `any` (what `JSON.parse` returns, used as it is) is not found
by it, which is why each parse is listed here. Casts stay: the DOM gives an `Element` where
the markup guarantees an `HTMLInputElement`, and a cast says so in one place. An app's own
scripts are not held to this; `corten check` checks them with the same compiler options.
The runtime's minified build (gzip level 9, against the change before it, `27530e82`):
`corten.js` 14,592 to 14,794 bytes, of which the feed's checks are 129 (measured by building
with `snapshotOf` giving its input and `patchOf` the parsed JSON, unchecked) and the rest 73;
`format.js` 1,499 to 1,492.
One limit stays: a tab left open across a deploy that changes `Row` keeps the app's script
it loaded, and the new server's snapshot (a new generation, so the stream resyncs) gives that
script rows of the new shape. If its `patch` throws on one, that write is lost until the next
snapshot, since `seq` moved on before the script ran; if its `snapshot` throws, the snapshot
is fetched again after the backoff. The live-data guide says to keep a deploy's `Row`
readable by the script before it. Reloading open pages when a feed's generation changes
would close it, and is not done here.
Not chosen: validating rows from a schema the server derives (bytes for every app with a
feed; the rows match the server's `Row` except across a deploy, and there a check against
the old script's schema would refuse the new rows rather than let them throw in the script,
so the write would be lost all the same); a schema library (a dependency
for the few values that come from outside); checking only that a patch is JSON (a change
without an `id` would reach the script's `patch` and throw in the app's code, after `seq`
moved on).

Stands on: measured (each `JSON.parse` and `res.json()` in the runtime and each `any` in
the scripts, inventoried on `c65c10ec` and `648617e3` (tag `evidence/script-boundaries-1039`), 26 uses on each; the sizes above;
the check's time next to `JSON.parse` alone, patches of 1, 10 and 100 changes of a
nine-field row, medians of 15 alternating 100 ms rounds, three runs in Chromium 156 through
Playwright 1.64.1 on a busy workstation: the full check -1.6% to 8.0% over the parse, and
`JSON.parse` against itself -8.1% to 6.6%, so the check's cost is within what this timing
can resolve; the probe is `bench/browser/feed-check-cost.mjs`, committed after those runs, and
one run of it on 2026-11-09, in Chromium and in Node, gave the check -7.5% to 14.2% over the
parse and the parse against itself -9.6% to 6.8%); platform (JSDoc and TypeScript types are erased at run time, `JSON.parse`
returns `any`, `EventSource` fails a stream whose type is not `text/event-stream`, and
TypeScript 7.0.2's DOM library declares `window.navigation` always present, although not all
supported browsers have it, with `NavigateEvent.info` as `any` and `NavigationResult`'s promises
optional. The runtime widens navigation to `Navigation | undefined` at this boundary and
checks availability before use; `go` casts only after its caller's availability check);
reasoned (a value the checker
did not see made is only as typed as its producer: the server's rows are, an older runtime's
reading of a newer protocol and old storage are not); value (Correctness and reliability
first, a patch's write never lost without a snapshot; Mistakes fail at compile time, Values
4; Fast, and proven fast, Values 1, which is why the rows are not checked).

Revisit when: TypeScript's DOM library gives `NavigateEvent.info` a checked type or changes
the Navigation API shapes the runtime uses; the browser gets a
way to check JSON against a schema without a library; or a feed carries rows the server did
not type (a feed relayed from another service); or open pages reload when a feed's generation
changes, which ends the limit above.

Last checked: 2026-11-11, the sizes against `27530e82` (esbuild 0.28.2 and terser 5.51.2) and
`scripts/checks/escapes.mjs` on the change; 2026-11-10, TypeScript 5.9.3 on `560c4cf7` and the change
(the explicit-`any` count, 26 and 0); 2026-11-08, TypeScript
6.0.3 on the change, which checks clean, and the timings in Chromium 156 (Playwright 1.64.1),
again on 2026-11-09; 2026-11-14, reopened for TypeScript 7.0.2 on `4cbc5e627` and the change:
its DOM declarations read, the redundant Navigation API declarations removed, the runtime
type-checked and its minified build checked unchanged, and the existing unsafe-escape
fixtures run through TypeScript 7's native parser API; 2026-11-14, TypeScript 7.0.2 on
`c34532753` and the change: the helper's unchecked `info` reproduced by the compiler probe,
then both helper and listener checked through the shared event typedef and the probes;
2026-11-14, at `727130519` and the change: the optional Navigation API boundary restored,
with a compiler probe requiring TS18048 for an unguarded read;
2026-11-14, at `630ceb703` and the change: dialog and toaster use lib.dom's Navigation
types rather than hand-declared shapes, with an optional boundary for older browsers.
Their scripts and the runtime checked with TypeScript 6.0.3 and 7.0.2 (both pass);
2026-12-21, TypeScript 7.1.2 on `34825cb71` and the change: its DOM library still declares
`navigation` always present, `NavigateEvent.info` as `any` and `NavigationResult`'s promises
optional, and the runtime type-checks with it and with 6.0.3.
