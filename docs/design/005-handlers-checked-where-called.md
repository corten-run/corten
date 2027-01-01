# <a id="choice-handlers-checked-where-called"></a>**Handlers are checked where they are called.**

[Back to the design index](../design.md#choices)

The compiler reads each script's JSDoc, so a
call with a ref on the wrong element, an event of the wrong type, a value of the wrong type or
a handler the script does not export fails to compile at the call. No generated declarations
are needed between markup and script, and none can be stale. Scripts are JavaScript with JSDoc,
not TypeScript source: `tsc` checks both, and the call check, the generated declarations and
data read at run time are the same either way. The macro already reads TypeScript's type syntax
inside JSDoc, so the call check would carry over; what TypeScript source adds is a step before
serving: full TypeScript needs code emitted for `enum`, namespaces and parameter properties, so
a build step; erasable-only TypeScript (TypeScript 5.8's `erasableSyntaxOnly`) needs a pass that
blanks its type syntax (annotations, `as`, `satisfies`, `!`, type parameters and arguments,
`interface`, `type`, modifiers, overloads, type-only imports and more) and keeps up with each
TypeScript release. Moving every script to TypeScript would still leave one format, so the
choice rests on that step, which JavaScript does not need, against the few checks below, each of
which JavaScript can be written to get too (a JSDoc type, a rest parameter; a class's only by
restating its fields). Stricter checks of a body are `tsc` options, which hold for JavaScript as
for TypeScript
([#1038 Evaluate script safety checks beyond strict, including indexed access and exact optional properties](https://github.com/corten-run/corten/issues/1038)),
and data read at run time is unchecked in either
([#1039 Audit runtime data boundaries and unsafe any escapes behind Corten's script type-safety guarantees](https://github.com/corten-run/corten/issues/1039)).

Stands on: bet (the JSDoc types the compiler reads cover what handlers take: elements and their
lists, maps and views (`Holds`), events, `AbortSignal`, strings and lists of them, numbers,
booleans, element ids, routes and feed URLs, messages, formats, groups (a `@typedef` of these,
one object argument), and any value of a Rust type through its generated declaration; a type
it cannot check a call against, a set of names written as string literals, any other JSON
shape or an element or event in another shape, refuses the call rather than taking anything,
and only `unknown` takes any argument but a form field (which needs the control's type to know
what to find, [Choice 57](057-field-arguments.md)), since it claims nothing the call does not
check);
platform (apps require TypeScript 6.0 or later for the runtime's Navigation API DOM types;
TypeScript 7.1.2 is pinned for framework CI to match npm's newest stable release installed by
the getting-started guide. It checks JSDoc types as it checks annotations, except where
JavaScript infers a type, in the cases probed so far: a property first given after an empty
object literal, which a JSDoc type on the object catches; a value whose type nothing fixes (an
untyped `new Promise` or `new Set()`, a type parameter no argument decides), `any` in JavaScript
and `unknown` in TypeScript, which a JSDoc type fixes; a function called with `new` that sets
`this`'s properties, and extra arguments to a function reading `arguments`: 6.x accepts these
in JavaScript and 7.1.2 refuses them (a class and a rest parameter fix them); and a property
a class's constructor or method sets first, which JavaScript takes as declared even when the
class declares its fields, so a misspelled write is
flagged only when `this` is retyped to a typedef that repeats the fields (`@this` on a method, a
cast in the constructor), and a read of the misspelled name only when a method other than the
constructor set it and `undefined` is not accepted, and a field declared with no value that the
constructor writes only through such a typedef is refused under `strict` by 7.1.2 (TS2564) and
accepted in JavaScript by 6.0.3, so it is declared with a first value; TypeScript 5.8 added
`erasableSyntaxOnly`.
TypeScript 7.1.2 exports its native parser through `typescript/sync`, `typescript/fs` and
`typescript/ast`; its root still exports only `version` and `versionMajorMinor`. The
repository's AST checks import those three entry points, with the root dependency pinned exactly
to `7.1.2` in `package.json`
and the lockfile, not a compatible-version range, and `corten check` in a checkout finds it
as `node_modules/.bin/tsc`, as it finds an app's);
reasoned (with the check at the call, no declarations sit between markup and script to go stale;
component behavior is exported functions, not classes; the runtime has two hand-written
classes, `<corten-live>` (its fields `source` and `applied`) and `corten/read`'s `ReadError`
(`status` and `redirected`; its `name` is a field's first value), and each declares its fields
and writes them only through a typedef of them (`LiveFields`, `ReadErrorFields`), so `tsc`
refuses a misspelled write in either; `scripts/checks/escapes.mjs` lists the two, keyed by the tag
`customElements.define` gives `<corten-live>`, fails when the runtime, kit, template or example
scripts gain a class or lose one, and refuses a class's public field written through a `this`
that no cast or `@this` tag types (by assignment, `++`, `delete`, a `for` target or
destructuring), which `tsc` accepts, and a `this`, typed or not, handed first to
`Object.assign`, `Object.defineProperty`, `Object.defineProperties`, `Reflect.set`,
`Reflect.defineProperty` or `Reflect.deleteProperty` named directly, whose keys no type
checks; a writer reached through an alias or a computed key, and a `@this` tag naming the class
rather than a typedef of its fields, are not seen, and review holds those; the classes it
generates, one per view (the macro writes them) and one per typed event (`assets.rs` writes
them), are typed by the declarations written beside them; each of the runtime's untyped `new Promise`s and `new Set()`s
was read, and none's value is used as a type it is not; the compiler's own parser API lets
`scripts/checks/escapes.mjs` inspect JSDoc and `scripts/checks/events.mjs` compare the compiler's DOM event
maps with `crates/corten-macros/src/dom.rs` without a separate parser dependency. Since 7.1
that API is released under `typescript/sync`, `typescript/fs` and `typescript/ast`, no longer
under `typescript/unstable/` (only `typescript/wasm` is marked experimental); 7.0 to 7.1 still
renamed its snapshot and filesystem calls, so the root stays pinned exactly and the negative
parser fixtures stay, and a compiler update is a change of its own); measured (deck-builder's and
seller-desk's largest scripts and three small handlers, converted to TypeScript, surfaced no
bug; esbuild 0.28.2's output (`--format=esm`), which stands in for either language since Corten
serves esbuild's output for neither, with whitespace and comments removed was the same bytes,
17,424 and 4,358, and its plain output differed by comments and the parentheses a JSDoc cast
needs, 22,498 against 22,046 for deck-builder; `tsc` on the repository took, on TypeScript
5.9.3, 6.6 to 7.3 s with them as JavaScript and 7.6 to 8.7 s as TypeScript, three runs each, not
alternated, on a loaded machine, so no difference in time is claimed; no empty object literal
given properties later and no function called with `new` is in the repository's scripts, and
none reads `arguments`); value (a wrong call fails to compile, Values 4; one authoring format,
Values 5, which keeping JavaScript holds without a migration; no build step and no
syntax-removal pass in a macro that depends on nothing, Values 6).

Revisit when: an example or a kit component has to take `unknown` where a precise type would
serve it, because no checked type or generated declaration fits, so a wrong call compiles; or
JavaScript gains type syntax of its own (TC39's type annotations proposal), which a script
could carry in place of JSDoc; or a script needs a check `checkJs` cannot give with a JSDoc type
(an object built up a property at a time that cannot be written as a literal or a typed value);
or a component or the runtime has a hand-written class beyond the two that
`scripts/checks/escapes.mjs` lists, or one of those writes a field other than through its typedef, or a
function called with `new` sets properties it does not declare, or a function reads
`arguments`; or TypeScript stops reading a JSDoc form the scripts use (7.0 dropped several,
among them `@enum`, `@class`, Closure function types, a bare `?` or postfix `!`, and a value written where a type belongs, none of
which they use); or a TypeScript release changes what the probes behind the measured premise
show; or a TypeScript 7.x update changes or removes the sync, filesystem or AST APIs they use,
or TypeScript commits to keeping them compatible across minor releases (then a version range
could replace the exact pin); or the
`@typescript/typescript-<platform>-<arch>/lib/lib.dom.d.ts` package layout that
`scripts/checks/events.mjs` resolves through the root compiler changes; or the runtime or kit
needs a DOM type unavailable at the TypeScript 6.0 minimum (CI checks both 6.0.3 and 7.1.2),
or TypeScript changes the checked-JavaScript inference differences at that minimum.

Last checked: 2026-12-14, in Chromium 160, Firefox 162 and WebKit 27.2 (Playwright 1.66.0 on
Linux), an image's `error` was an `Event` and `new FormData(form)` fired a `FormDataEvent`;
2026-11-07, at `cdbe4392`: every parameter a handler in the repository took as
any JSON value was listed (seven: six typed events imported in a JSDoc `@import`, now each its
`#[event]` type, and one test script's object type, now a generated declaration), and the
fallback now refuses the call
([#1037 Unsupported handler parameter types can silently fall back to unchecked Rust-to-JS arguments](https://github.com/corten-run/corten/issues/1037));
2026-11-07, TypeScript 5.9.3's lib.dom event maps against the events `on:` types, at `f686fd88`
(five typed `Event` that lib.dom types more narrowly; `formdata` and `securitypolicyviolation`
now take theirs, and an element's `error`, `abort` and `progress` were probed as plain `Event`s
in Chromium 156, Firefox 157 and WebKit 27.2; a media element's `resize` is one in the HTML
standard's event table, not probed), held by `scripts/checks/events.mjs`
([#1072 A formdata handler cannot take its FormDataEvent: the event map types formdata as Event, so since the handler check a lib.dom-typed handler does not compile](https://github.com/corten-run/corten/issues/1072));
2026-11-10, JSDoc against TypeScript source at `c480d006` with TypeScript 5.9.3: deck-builder's
and seller-desk's largest scripts converted by TypeScript's own JSDoc-to-annotation fix (148
and 44 edits, two syntax fixes by hand, 0 errors), and the JSDoc in the 33 component, example
and template scripts listed (492 `@param`, 84 `@type`, 24 `@typedef`, about 40 casts, 16
`@import`), and all 62 scripts `jsconfig.json` checks besides its test fixture, the runtime's
included, compiled as TypeScript to find a property first given by assigning it (none: the three
such errors were types JSDoc gave that the copy lost), the template's and two kit handlers
converted by hand (0 errors), esbuild 0.28.2 run on the converted pair, `tsc` timed three times
on each, TypeScript 5.8's release notes read for `erasableSyntaxOnly` and 7.0's for JSDoc, and
TypeScript 7.0.2 run on the repository's `jsconfig.json` (0 errors) and on the same probes
(the same results as 5.9.3, but for a function called with `new` and a call with more arguments
than a function reading `arguments` declares, which 7.0.2 refuses), and the repository's scripts
searched for each, the first through the TypeScript copy (no TS2683 or TS7009), the second with
`rg` for `arguments` (only in comments)
([#1040 Reassess JSDoc versus TypeScript for component scripts using measured safety and authoring tradeoffs](https://github.com/corten-run/corten/issues/1040));
2026-11-14, TypeScript 7.0.2 on `4cbc5e627` and the change: `tsc -p jsconfig.json`, including
every `@ts-expect-error` in `scripts/checks/typecheck-fixture.js`, passes. Moving the compiler reopens
the compiler premise, not the authoring format: the known inference limits above remain
reasons for precise JSDoc, not a serving-time syntax pass. Three sequential wall-time
runs on the same workstation: 5.9.3 took 4.532, 3.697 and 4.178 s, and 7.0.2 took 1.389, 1.064
and 0.962 s (medians 4.178 and 1.064 s, not alternated, not a controlled performance claim).
The event-map check now reads 7.0.2's own DOM library through its native AST API. `input`
remains `Event` because a select or checkbox fires a plain event, unlike a text edit's
`InputEvent`. The old JavaScript parser API is gone, so the event and unsafe-escape checks
use the native API too, with their existing negative fixtures retained.
The [HTML checkbox activation steps](https://html.spec.whatwg.org/multipage/input.html#checkbox-state-(type=checkbox))
were read for the plain `input` event (no interface override);
2026-11-14, TypeScript 7.0.2's installed `package.json` export map, `lib/version.cjs` and
root module exports inspected at `e8d4165cd`: only version information was stable, and all
parsing entry points were explicitly unstable. The exact pin is retained. The AST checks
and their negative parser fixtures are exercised by the root `npm run check`;
2026-11-14, at `face427ab` and the change: the former browser harness reproduced a classic-API failure. Root `typescript` 5.9.3 restored solely for those benchmark
consumers, with 7.0.2 under `typescript7` explicitly selected by Corten's CLI, root compiler
and AST checks. This corrects the earlier assumption that app-local pins covered all bench
consumers: the evidence harness also imports the root compiler;
2026-11-14, reopened at `727130519` and the change: apps require TypeScript 6.0 or later
(5.9.3 lacks the Navigation API declarations), the CLI rejects older versions explicitly,
and its alias lookup is confined to the checkout supplying `crates/corten/js`, never a
registry dependency or arbitrary ancestor. The escape scan parses all files in one native
session rather than starting a process per file. Three sequential wall-time runs of
`node scripts/checks/escapes.mjs` before batching: 9.392, 8.134, 8.427 s, after: 2.431, 2.337,
2.255 s (medians 8.427 and 2.337 s on the same workstation, not controlled for load);
2026-11-14, at `630ceb703` and the change: external TypeScript 6.0.3 and pinned 7.0.2
run on `jsconfig.json`, including the runtime and kit (both pass). CI now installs 6.0.3
outside the repository and runs that same config, so the minimum is continuously checked.
The constructor-function and extra-arguments JavaScript probes were run with both:
6.0.3 accepts them, while 7.0.2 reports TS2683, TS7009 and TS2554.
The minimum comparison uses semantic-version precedence: 6.0.0 prereleases are below
stable 6.0.0, while 6.0.1 and 7.0.0 prereleases are above it. The CLI's version-boundary
regression was reproduced with 6.0.0-dev.20250801 and the boundary cases checked at
`f46913f75` and the change;
2026-11-20, at `cdd1525e0` and the measured head `60f89ec39`: separating the benchmark
parser let the root move to 7.0.2 and removed the compiler alias and CLI lookup for it;
2026-11-22, at `06d7a766a` and the change, with TypeScript 6.0.3 and 7.0.2 on `jsconfig.json`:
the scripts it checks, searched for a class with 7.0.2's parser (`scripts/checks/escapes.mjs`), have
`<corten-live>` and `ReadError`, besides the typing fixture's two and the declarations of
generated classes. As written there, a misspelled `status` in `ReadError`'s constructor
failed only at the fixture's typed read of it (TS2551), and a misspelled `redirected`, or
either of `<corten-live>`'s two writes misspelled, passed on both. Written through a typedef,
each of the four misspellings is refused at the write (TS2551) on both, a misspelled field
declaration at each cast (TS2352), and a plain `this.` write is still accepted by `tsc`, so
`scripts/checks/escapes.mjs` refuses one (its test writes it each of those ways, and restoring either
class's plain write fails the scan at that line). `tsc` also accepted
`Object.assign(this, { redirecetd: redirected })` in `ReadError`'s constructor, after which a
redirect's error had `redirected` false, and the scan refuses that form too. 7.0.2 refused the fields declared with no value
(TS2564), 6.0.3 accepted them;
2026-12-13, at `fc6340860` and this change: removing the Fullstack Browser binding
parser removed the last benchmark harness import of the classic API. Its separate package
and install steps are gone. The framework still checks both supported compilers;
2026-12-21, reopened for TypeScript 7.1.2 on `34825cb71` and the change: the
[7.1 release notes](https://devblogs.microsoft.com/typescript/announcing-typescript-7-1/) list
`typescript/sync`, `typescript/fs` and `typescript/ast` as the release's API and mark only
`typescript/wasm` experimental, and 7.1.2's installed export map has no `./unstable/*` entry,
so the condition that TypeScript ship a stable parsing API is met and removed. The AST checks
moved to those entry points, `createSnapshot` and `getConfiguredProject` replacing 7.0's
`updateSnapshot` and `getProject`, which is why the exact pin stays. Their negative parser
fixtures and `npm run check` pass on 7.1.2.
