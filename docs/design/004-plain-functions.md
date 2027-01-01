# <a id="choice-plain-functions"></a>**Plain functions, not a client framework, by default.**

[Back to the design index](../design.md#choices)

A handler is an exported function the
markup calls with the elements it uses, run by one delegated listener per event type; there
is no component instance, lifecycle class or hydration in the browser. Rows a script changes
often are views: generated classes that read and write the server-rendered elements.
A boolean can switch one class with `class={selected.then_some(Selected)}`. The compiler
resolves `Selected` to [the stylesheet's](006-plain-css.md) class for both the server's
markup and the generated view, whatever else has that name there. A fixed outside
name (`selected.then_some("danger")`) has no component constant to check, so the markup
names it once. The handler still sees only a boolean. No writable class string or inline
style crosses that boundary.
One replaceable branch can use `view(host, View, template)`: a DOM operation beside `rows`,
not another component model. Its server-rendered root id identifies the branch; existing
`keep`, typed events and `signal` still own state, communication and cleanup.

Stands on: measured (the client-heavy table in performance.md, round browser-4, the median of 30
loads: views take over 1,000 server-rendered rows in 10.2 ms, Solid, Svelte, Vue, React and
Remix in 16.2 to 131 ms; Solid, the nearest, takes 1.6 times as long, against 3.3 times in
round browser-3, 19.6 ms against 6.0 on another CPU, Chromium and runtime. Each is one round of
a number that has moved between runs: browser-2 measured 29.5 ms for views and three reruns of
that step 4.9, 20.7 and 6.3 ms. In browser-4 about half the loads had a long frame of
rendering before views were ready, which takeover leaves out (a median of none in browser-3), and
the page, though ready sooner than in browser-3 as every app's was, was ready after Svelte's and
Vue's, where in browser-3 it was the first framework ready. Part of that rise was the runtime's
own evaluation at load, measured on one Intel Core i9-10885H laptop with browser-4's Chromium
(156.0.8078.4), `bench/browser/ssr.mjs` and performance marks in copies of the page: taking
turns with `77002fe`, the round's commit took over 4.24 ms slower (standard deviation 1.03) in
8 pairs of 30 loads and 2.96 ms slower (0.62) in 4 more, Solid -0.19 and -0.20 ms, and its
evaluation, the median of the loads with no long frame, was 9.4 ms against 5.9 (+3.5 ms, no
spread recorded), spent in four startup steps that did work nothing used or did it the slow way
(reading every `data-ref`'s name, a `details, dialog` query over the whole page, the layout
snapshot's regular expressions, and looking for missing meta tags through the whole page). The
round's median load had a long frame, on which takeover reads about 9 ms higher, so part of 6.0
to 10.2 ms is probably that.
[#1246 Runtime: cut startup work on a long page (#1222)](https://github.com/corten-run/corten/pull/1246) cut that evaluation: in another session on the same laptop and Chromium, against a base
(`8c2a1b71`) with the round's runtime, evaluation fell 4.14 ms (standard deviation 0.16; base
10.15 ms, 9.90 to 10.70, against 6.00, 5.90 to 6.40, medians of 6 runs of 30 loads each), and
the takeover of the loads with no long frame 3.91 ms (standard deviation 2.40) over 8 pairs of
30 loads, with Solid, the control, at -0.31 ms (standard deviation 0.85). The two sessions
measured the same runtime at 9.4 and 10.15 ms, so their differences compare (+3.5 ms, then
-4.14), not their levels. The round's 10.2 ms is the number until the next browser round
measures takeover again
([#1222 Taking over 1,000 server-rendered rows rose from 6.0 to 10.2 ms in round browser-4 while Solid's, Svelte's, Vue's and React's fell](https://github.com/corten-run/corten/issues/1222)));
reasoned (nested branches need the same typed-template check and CSP custom-property
application as rows; centralizing those does not require tracking application state);
platform (`classList.contains` and forced `toggle` let a view read and change one token
without replacing the others; a data attribute alone cannot select an outside rule); value
(one way to give an element behavior, Values 5).

Revisit when: a client framework takes over server-rendered rows as fast as views in the
client-heavy table, with no hydration (not met in browser-4, one round: the nearest, Solid,
hydrates and takes 16.2 ms against 10.2, though it already creates rows faster); or apps'
handlers keep repeating state that crosses components, which a framework would hold once. The
nested deck preview exercises that boundary: draft data stays in its owner, while `view` owns
only adoption and cloning. Revisit that split if more screens need another state/lifecycle
mechanism, or if its root-id identity cannot express their branches. Revisit the single-class
binding if handlers still have to edit class lists by hand to reflect a boolean.

Last checked: 2026-11-11, the client-heavy table, round browser-4 on a Xeon Platinum 8358, on
`3fb4b1ac`; 2026-10-23, round browser-3 on a Xeon Platinum 8280, on `77002fe`; 2026-10-23,
browser-2 and its three reruns, recorded in the browser benchmark's README at `0cda9827`;
2026-11-11, an A/B of `3fb4b1ac` against `77002fe` with `bench/browser/ssr.mjs` on an Intel
Core i9-10885H laptop, Chromium 156.0.8078.4; 2026-11-11, paired runs of `8c2a1b71` against
`8c9e84fd` (the startup change), the same laptop and Chromium; 2026-11-06, nested deck preview
and connected-tree measurements on `fc09b98d`. Class binding: 2026-12-13, the watchlist
generated-view smoke for server-rendered, retained and cloned rows and a named form control.
