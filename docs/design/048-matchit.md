# <a id="choice-matchit"></a>**Every app uses the exact matchit version Corten tests, 0.9.2.**

[Back to the design index](../design.md#choices)

`crates/corten/Cargo.toml` requires `=0.9.2`, not a caret or tilde. The exact pin is what
fixes [#1368 A new app resolves matchit 0.8.6 while Corten tests on 0.8.4, and the two match an empty path segment differently](https://github.com/corten-run/corten/issues/1368):
with `0.8`, a fresh app's lockfile took 0.8.6 while the workspace's held 0.8.4, and a patch
release (0.8.5) had changed what an empty segment matches, so no looser requirement holds
every app to the matcher Corten's tests ran. A later matchit release, a patch included, is
taken only by changing the pin and running the edge-path tests again.

Which version is the smaller question. For the routes Corten's macros and areas insert,
0.8.6 and 0.9.2 match and insert alike: `Node::at` is the same in both, and every conflict
check 0.9 adds needs a parameter with text before or after it in its segment, which no such
route has (`route_shaped` and `parse_path` refuse text before a parameter, and Corten strips
the text after one before inserting it). 0.9.2 was chosen as the maintained line: 0.8.6
(January 2025) is 0.8's last release, and 0.9.0 to 0.9.2 have followed since October 2025,
so a fix lands where the pin can take it without a minor-version move. `=0.8.4` was weighed:
it keeps the matcher every app has tested with and costs no instructions. It lost on
correctness and reliability, which the conflict order puts before the instructions. Upstream
calls its empty-value matching a bug: matchit 0.8.5's release note says "Fixed a bug where
empty route parameters were accepted"
([ibraheemdev/matchit#60 Reject Empty Route Parameters](https://github.com/ibraheemdev/matchit/pull/60)).
The bug gives a wrong answer: under 0.8.4 an empty value lets a parameter route shadow a
catch-all, so `/x//y` reaches a POST-only `/x/{a}/y` instead of a `/{*page}` page, and a
GET there fails (`tests::url::serves_agrees_with_the_router` now requires the page to answer it).
And 0.8 gets no more fixes; they ship only on 0.9.x, so a pin on 0.8.4 would take the next
one only through a forced minor-version move. 0.8.4 also matches an empty value in some
places and not others: as the first segment (`//posts` reaches `/{user}/posts` with `user`
empty) and between segments (`/items//edit` reaches `/items/{id}/edit`), but not at the end
(`/items/` reaches no `/items/{id}`). That inconsistency alone is a Value 5 point, which
ranks below the instructions, and is not why 0.8.4 lost. Links already refused an empty
value at both ends, for different reasons: at the start because a browser reads `//posts`
as another host, at the end because the router missed it. Corten no longer
depends on axum, so card-market's comparison-only axum 0.8.9 keeps its own matchit 0.8.4.

This is breaking for apps tested with 0.8.4: a parameter must be nonempty even before a
slash (`/items//edit` no longer matches `/items/{id}/edit`), and links refuse that empty
value as they already refuse one at the start or end. Without another matching route it is a
404; a catch-all can now answer where an empty parameter used to shadow it, including a
POST-only parameter route that previously caused a GET to fail. Catch-alls still carry
empty inner segments.
Corten keeps one suffix convention: it inserts `{name}text` as `{name}` and checks the
suffix itself, so suffix-only alternatives remain conflicts, and no fallback catches a
missing suffix. A `Route` written by hand and given to the hidden `Routes::__route` can put
text before a parameter (`/a{x}/{y}`); such a route meets 0.9.2's conflict rules, and
`Router::new` names the rejected path and the conflicting route at startup.

Known limit: for those hand-written routes 0.9.2 refuses some pairs in one insertion order
and takes them in the other, though no path is ambiguous between them. `/{z}/b` added after
`/a{x}/{y}` stops the app, and added before it starts and answers each route's own paths;
likewise `/{z}/b` after `/a{x}`, and `/{slug}/more` after `/shop{x}/desk` (0.8.6 takes all
three in either order). Reorder the routes, or drop the text before the parameter, which no
derived route has anyway. `tests/matchit.rs` and
`tests::url::a_prefixed_hand_written_route_conflicts_in_one_order_only` hold this, so a matchit
that fixes it fails them and this paragraph goes.

What the exact pin costs: Cargo allows one semver-compatible version of a crate in a build,
one 0.9.x here, so an app with another dependency that requires matchit 0.9.3 or later (a
future axum, say) cannot resolve until Corten moves the pin; and a matchit fix, a security
fix included, reaches apps only in a Corten release. The matched request costs about 50
instructions more (0.29%), and an unknown path about 11 more (0.06%), measured below. The
cost most likely arrived with 0.8.6, not 0.9: 0.8.6 rewrote `tree.rs` and changed
`params.rs`, while from 0.8.6 to 0.9.2 `Node::at` is unchanged and `params.rs` only gains
`Debug` impls, so `=0.8.6` would likely cost about the same (reasoned from the sources, not
measured).
Correctness and reliability take those costs first: no app changes matcher with its
lockfile, and every app matches as Corten's tests do.

Stands on: platform (matchit 0.8.4, 0.8.6 and 0.9.2 registry sources: 0.8.4 admits empty
values before `/`, 0.8.6 and 0.9.2 refuse them; the 0.8.6 to 0.9.2 diff of `tree.rs` leaves
`Node::at` alone and adds only insertion checks, each for a parameter with a prefix or
suffix in its segment; crates.io's release dates for 0.8.6, 0.9.0, 0.9.1 and 0.9.2; Cargo
unifies semver-compatible versions, so one 0.9.x per build; matchit 0.8.5's release note,
"Fixed a bug where empty route parameters were accepted", from
[ibraheemdev/matchit#60 Reject Empty Route Parameters](https://github.com/ibraheemdev/matchit/pull/60));
measured (a probe of matchit 0.8.4 and 0.9.2, one router per question: on 0.8.4 `//posts`
reaches `/{user}/posts` with `user` empty and `/x//y` reaches `/x/{id}/y` beside
`/{*rest}` with `id` empty, while `/items/` reaches no `/items/{id}`; on 0.9.2 `//posts`
and `/items/` reach nothing and `/x//y` reaches `/{*rest}`); measured (callgrind 3.19.0,
release with thin LTO and glibc's allocator, three alternating runs each of
`tests/router_cost.rs`, 1,200 requests less 200 divided by 1,000, the merge `4c6ac3e3d`
against main `de46e974b`: a matched `/items/7/edit` request 17,413.113 instructions
(17,412.966 to 17,413.119) against 17,362.966 (17,362.943 to 17,363.075), and a 404 at
`/items/7/unknown` 19,095.113 (19,095.042 to 19,095.119) against 19,083.825 (19,083.792 to
19,083.919); the same at `0653768e1` against main `d2f885c3e`, before main's patch
stylesheets: 17,412.966 against 17,362.948 and 19,095.004 against 19,083.886); measured
(those two commits built with line tables, one run each, giving the same +50.0 and +11.2,
split by source file: the whole request is one
inlined closure, and in the matched request matchit's `tree.rs` counts 10 more and its
`params.rs` 9 more, standard-library slice, `Vec` and comparison code inlined beside them
about 21 more, `memcmp` 9 more and `memcpy` 10 fewer, and no Corten file more than 3; in
the 404 `tree.rs` counts 21 more, slice iteration 9 more, `params.rs` 5 fewer, `memcmp` 14
fewer and `memcpy` 10 fewer: the cost is matchit's lookup and parameter code, not Corten's);
reasoned (that lookup and parameter code is 0.8.6's: `tree.rs` differs by 954 changed lines
from 0.8.4 to 0.8.6, and by 267 from 0.8.6 to 0.9.2, none of those 267 in `Node::at`;
`params.rs` by 55 and then 11, the 11 being `Debug` impls; so `=0.8.6` would likely cost
the same; not measured); reasoned (an exact pin makes a new app
and the workspace resolve the same matcher, independently of axum; `tests/matchit.rs` asks
matchit itself about values, catch-alls, trailing slashes, `%2F`, the fallback from a
refused empty value to a catch-all, longest prefixes and suffixes, conflicts in either
order, the order-dependent conflict above, an empty route and the nonconflicting suffix
cases fixed in 0.9.1 and 0.9.2; the scope differential test checks that no matched path
loses its area's or API's settings); value (correctness and reliability first, then
measured request work, with one matching convention and a deliberate dependency, Values 1,
5, 6 and 9).

Revisit when: the pin changes, a matchit fix affects a route Corten accepts, the direct
matching or scope tests fail, or an app needs suffixed alternatives that Corten's
whole-segment convention refuses; matchit publishes any release after 0.9.2, or an advisory
names 0.9.2 (read it, and take a fix in a Corten release); an app reports that it cannot
resolve beside a dependency that needs a later 0.9.x; or a derived, area or API route may
put text before a parameter, which would bring the order-dependent conflict to every app.
Re-read insertion errors and the scope count with any version change, and measure matched
and unknown requests before taking it.

Last checked: 2026-11-13, matchit 0.8.4, 0.8.6 and 0.9.2 registry source read, including
`tree.rs`, 0.9.2's `error.rs`, `lib.rs` and `tests/insert.rs`, against Corten at `0ff569c69`;
2026-11-13, the four direct matching tests failed on 0.8.4 and passed on the exact 0.9.2
pin, with all 17 dispatch tests passing after the deliberate empty-value change;
2026-11-14, the 0.8.6 and 0.9.2 sources diffed file by file, and the order-dependent
conflict run on both (0.8.6 takes every pair in both orders); 2026-11-14, crates.io's
list of matchit releases read, matchit 0.9.2 the newest (published 2026-04-08) after 0.9.1,
0.9.0 and 0.8.6; 2026-11-14, the matched and
unknown requests counted at `4c6ac3e3d` against `de46e974b` and at `0653768e1` against
`d2f885c3e`, with the same harness copied into each base snapshot, rustc 1.99.1 and
valgrind 3.19.0, and the cost split by source file at the second pair;
2026-11-14, the six direct matching tests, 17 dispatch tests, scope differential and the
hand-written order-dependent conflict test passed in the full debug tests of `0653768e1`
and of the merge `4c6ac3e3d`; 2026-11-14, matchit's release notes for 0.8.4, 0.8.5 and
0.8.6 and [ibraheemdev/matchit#60 Reject Empty Route Parameters](https://github.com/ibraheemdev/matchit/pull/60) read, a probe of matchit 0.8.4 and 0.9.2 run on `//posts`,
`/x//y` and `/items/`, and the 0.8.4, 0.8.6 and 0.9.2 sources line-counted file by file.
