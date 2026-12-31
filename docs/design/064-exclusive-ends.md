# <a id="choice-exclusive-ends"></a>**Any-step bounds use native hints and check exclusive ends on the server.**

[Back to the design index](../design.md#choices)

HTML has no exclusive number bound. For both `f32` and `f64`, emit the
endpoint itself as `min` or `max`, just as for an inclusive bound. The hint is advisory.
The cost is that an endpoint can reach the handler, which runs the authoritative
`Bounds` check and refuses it with a typed field error and HTTP 422 on a form POST.
Show the logical rule in a visible hint and in the field error.

Correctness and HTML that works on its own matter more than blocking every invalid
value early. Moving a hint inward can stop a server-valid submission before the handler
sees it. Firefox can read an excluded `f64` endpoint and the next float as the same number.
Chromium and WebKit can reject a decimal Rust rounds inward even against a serialized
`f32` rounding midpoint, and a shortest spelling of an excluded `f32` can itself land on
that midpoint. Keep the ordinary native hints instead of trying to encode exclusivity in
an inclusive attribute, or replacing number inputs with a parser or input mask.

Known limit: even with unshifted hints, Chromium and WebKit can block a server-valid
decimal spelling about one float step inside an exclusive end. For an `f64` minimum of
`0.0010000000000000002` (emitted as `1.0000000000000002e-3`), both block the fixed
spelling `0.0010000000000000005`, which `Bounds::read` accepts as the next float.
Keep native feedback for ordinary fields. An app that needs these values can omit the
native range hint on that field and enforce the exclusive rule on the server alone.

Any-step bounds and programmatic prefills share one formatter, using exponent notation
past 18 digits written out. The digit budget governs notation, not logical ranges.
Plain inputs use `Bounds::input_value`, which `NumberField` also uses; it preserves
submitted text on redisplay. A stepped prefill can use a finer minimum's decimal places.
For an `f32` whose binary spacing can round away a grid digit, it can also use another
spelling at the step's precision, even with a zero minimum. In both cases a point on the
drawn grid must read as the same stored float. Synthesize only fixed
decimals: retain at most 18 fractional places and require the aligned minimum, step, point,
and distance from the minimum to fit 18 digits. Chromium and WebKit truncate long fixed
hints and can disagree on spellings equivalent as `f64`: with `min=1e-19`, `step=1e-18`,
they block `0.009007199254740991` but accept `90071992547409911e-19`, which reads as the
same `f64`. Firefox refuses both for this grid. That favors no exponent spelling: fixed
decimals stay the rule because of the exponent miscomparison at a negative maximum below.
The limit bounds what Corten synthesizes,
not what every browser will submit. Within it, with `min=1.0000000000000002` and `step=1`,
Firefox refuses both `2` and the exact grid point `2.0000000000000002`; Chromium and WebKit
accept both. When the drawn bounds or a point need more precision, keep the ordinary step
formatting, which may round the display or leave it off the grid. Standalone `Entry`
attributes keep their formatting.

The inclusive maximum of a stepped `f32` may need the same repair as its prefill.
Keep the drawn cap if the grid point at or immediately below it already reads as
that float. Otherwise, write the first grid point above the cap only if it fits
native decimal precision, reads as the exact same bits, and the typed grid admits
the cap. Use that spelling for both the native maximum and a prefilled cap. The
logical bound and submitted text stay unchanged.

A negative maximum finer than the step can round *up* toward zero in
native validation. With `min=-0.01`, `max=-0.0010000000000000002` and
`step=0.001`, the last legal point is `-0.002`. Without script, Chromium,
Firefox and WebKit let Arrow Up reach `-0.001` and submit it. The handler
checks the original bound and returns 422.

Keep the native maximum. `-0.0019999999999999999` and
`-0.0000000000000000019999999999999999e15` spell the same decimal.
Both read as `-0.002` in the typed handler, but Chromium and WebKit
compare the exponent spelling as `-0.001` for range validation. Any
`max` that rules out the forbidden step also blocks that valid submission.

**A stepped NumberField uses one decimal grid with script.** Keep the ordinary
`min`, `max`, `step` and prefill, including the native limitations above. Without
script a number input still has its own arrows and validation. With script, do
not delegate even a single step to the browser. Binary64 arithmetic can lose
the fractional part of an integer draft, and native decimal precision varies
too. For example, Chromium and WebKit can read a fixed `2.9e-18` as `2e-18`.
Shortening a step to `0.1` can yield the right first reading but the wrong
endpoint. Checking a few points cannot establish that the others work, and
checking a whole grid makes rendering depend on the number of steps.

Use the minimum and step strings already on the input. An integer's native
maximum is its last step. For a float, add the last decimal point separately:
align the displayed digits, floor the cap at the grid scale, then subtract
the remainder of the distance from the minimum modulo the step. Keep the
next point if it rounds back to the cap. For a subnormal cap, test that
reading directly: spacing no longer shrinks with magnitude. Limit the distance and result by
the handler's checked `i128` reconstruction, not by the size of the cap.
At that limit, if rounding makes the distance overflow on readback, use
the preceding float to bound the last step. A distant cap must not disable
the first ten steps. An unrepresentable origin or stride gives no selection.

The renderer counts leading fractional zeroes for the scale but can skip
them when reading the coefficient. At scale one it can round an integer
directly to the field's float type. For an ordinary stored prefill, after
any grid repair, multiply the binary significand by the power of five and
shift by the remaining power of two. Round once, ties to even. Multiplying
in floating point first can turn a near tie into a tie. Keep the standard
formatter when the short integer calculation does not fit.

The script scales decimal strings to integers. A snap counts as the first
step. For floats, skip neighbors that read as the current typed value, then
count the remaining nine steps for a page. If converting a draft to binary64
lands on a binary32 midpoint, use the original digits to choose the side:
rounding twice can skip an `f32` step or invent a change. Compare integer
drafts without rounding. At a limit keep the draft and send no event. Native validation can
still block a selected point or an equivalent endpoint spelling. Relax only
the conflicting hints for that selection. Undo only overrides the app has
not changed, on edit or a reset that was not cancelled.
Never rewrite a submission. The handler still checks the original bounds.

Concrete `f32` and `f64` constructors reject non-finite or reversed ranges, or ranges with
no representable member, using stable const comparisons and adjacent-float operations.
A stepped bound stays off an end by starting one step in.

Stands on: platform ([HTML's number state](https://html.spec.whatwg.org/multipage/input.html#number-state-(type=number))
and [floating-point syntax](https://html.spec.whatwg.org/multipage/common-microsyntaxes.html#floating-point-numbers));
measured (gallery POSTs at and just inside the `f64` minimum and `f32` maximum in three
engines, and the precise-end counterexample above); value (correctness, standards first,
and HTML that works without JavaScript).

Revisit when: HTML gains an attribute for exclusive number bounds, or browsers compare
native number hints at full double precision or consistently accept longer grid spellings.

Last checked: 2026-12-14, in Chromium 160, Firefox 162 and WebKit 27.2 (Playwright 1.66.0 on
Linux), native `checkValidity()` on the precise minimum and both longer grids above. Only Firefox
accepted `0.0010000000000000005`. Only Chromium and WebKit accepted `2` and `2.0000000000000002`
on the last grid. For `min=1e-19`, `step=1e-18` the fixed spelling failed in all three and
the exponent spelling passed in Chromium and WebKit, also on Playwright 1.65.1's Chromium
159, Firefox 159 and WebKit 27.2. This corrects the example, not a change in those builds;
2026-12-13, release Callgrind 3.26.0 on `9c1f109edc` and
`7cc0760f53`, one pair in each order. Rendering a field stored at zero
with maximum `1e-9` and step `2.9e-18` went from 9,350 to 8,671 instructions
in both pairs, with the same 928 HTML bytes. This counts the whole field,
not just the endpoint, and does not measure latency.
On the same candidate, UI Gallery's real-key and typed POST controls passed
in Chromium, Firefox and WebKit (Playwright 1.65.1). They cover fractional drafts, crossing zero,
both spellings of a negative endpoint, native submissions above a negative
cap, rounded caps, the last step on a fine grid, adjacent points
that read as one float, integers near the safe-integer limit, and the
browser's own number input without script;
2026-12-11, on `b97a2017`, UI Gallery's number-prefill smoke without
JavaScript in Chromium, Firefox and WebKit: each submitted the signed maximum for raw and
widget fields and refused the next grid point; 2026-12-03, Chromium, Firefox and WebKit
(Playwright 1.65.1) submitted
the untouched positive and negative `f32` maxima without JavaScript, in raw inputs and
`NumberField`. The handler read the same stored float and all three browsers refused the
next grid point on a separate load. On 2026-12-01, all three engines submitted the corrected
stepped prefill without JavaScript and blocked the old spelling; 2026-11-18, gallery POSTs without
JavaScript returned 422 at ordinary endpoints and 200 for inward values in all three engines
(Playwright 1.64.1). A separate probe confirmed the precise-end counterexample in Chromium
and WebKit.
