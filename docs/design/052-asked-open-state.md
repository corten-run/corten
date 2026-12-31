# <a id="choice-asked-open-state"></a>**A patch keeps what the user opened or closed, except that the element a `data-patch` answer replaces opens again when the user closed it and asked for it from outside it.**

[Back to the design index](../design.md#choices)

A
patch carries a `<dialog>`, `<details>` or popover the user opened or closed into the fresh
markup unless the server changed it from what it sent before
([#84 A patch or live fragment closes a <dialog> the user opened and folds a <details> they unfolded](https://github.com/corten-run/corten/issues/84)),
as it keeps a field they edited ([Limit 2](../design.md#limit-whole-element-patches)): what a screen shows
open belongs to the client showing it (README Value 8). That rests on the user's state being
newer than whatever the patch draws, which holds for a redraw nobody asked for (a live
fragment, a `ReadAgain` read, a script's `patch()`, a patch of a region around the element).
It fails for the answer to a press: a Preview button beside a dialog, in a `data-patch` form
whose answer draws the dialog `open`, opened it once, and after the user closed it the next
press sent the request, got the dialog drawn open and showed nothing, since the user's close
differed from what the server had sent
([#1371 A data-patch answer to a trigger outside a dialog cannot open it again once the user closed it: the patch keeps the user's closed state over the answer's open](https://github.com/corten-run/corten/issues/1371)).
The press is newer than the close. So when a `data-patch` submit's answer replaces a
`<dialog>` or `<details>` the user closed, draws it `open`, and the control that sent it is
outside that element, it opens, as drawn: a dialog markup draws `open` is not modal, so one
the user had modal opens modal only when the app makes it so, as
`on:connect={corten_ui::dialog::modal(target, signal)}` does when it joins the page (the issue's
sheet does). The control that sent it is the submitter; when there is none (Enter in a form
without a button, a script's `requestSubmit()`), the focused control if it is one of the
form's, else the form, so Enter in a field of a dialog that a form with no submit button wraps
is a press inside it. With a submit button outside the dialog, Enter goes through that button,
which the browser makes the submitter, so it is a press outside. A button inside a dialog that
names a form outside it (`form=`) is a press inside the dialog.
It only opens: one the user opened stays open whatever the answer draws, as the rule above
keeps it, since the issue asks for what the user closed to be asked for again, not for an
answer to close what they opened. Outside is where the control was when it was pressed: the
ids of the dialogs and `<details>` around it are read at the press, and a submit that waits
for a write's answer carries them until it is sent, so removing the control, redrawing the
dialog, replacing its form earlier in the same answer, or the write's answer redrawing the
button, while the answer is on its way, does not make a press inside one outside (a check at
the answer saw a removed button as outside every element and opened a dialog the user had
closed). A press inside the element (a refused form in a dialog
the user closed with Escape while it was on its way), the elements inside the one replaced,
and every redraw nobody asked for keep the user's. A `data-patch` submit answered with a whole
page, not a patch, redraws `<main>` from the new markup, its dialogs and `<details>` as drawn,
as on main, while the layout's elements outside `<main>` keep the user's. When the server draws
an open dialog closed, the runtime replaces it without calling `close()`. For a modal opened
by the [optional dialog widget](../guide/ui.md), the widget handles focus and sends `close` on
the attached replacement
([#1455 A patch that draws an open dialog closed replaces it without the browser's close: no close event, and focus does not return to its opener](https://github.com/corten-run/corten/issues/1455)).
A popover has no markup that shows it, so no answer can ask for one shown
and it stays as the user left it. A non-modal dialog the user closes while the answer to a press
outside it is on its way opens when the answer comes: the runtime knows the press, not what the
user meant by the close after it. A script's `requestSubmit()` while focus is outside the
form is a press outside, as the form is.

Not chosen: keeping the user's state only while the server's markup of the element is what it
was, so a dialog the server draws `open` again counts as the server changing it. It is wider
than the press: a live fragment that sends an open dialog again, as a ticker redraws the same
region, would open a dialog the user closed, the case #84 fixed. An attribute on the fresh
element that says to open it, which the runtime honours: an answer could then say it, but it
is a second way to open a dialog beside the markup's `open` and a concept of Corten's own,
for what the press already says (README Value 5). Closing an open dialog with `close()` when
the answer draws it closed: it was tried and taken out, since `close()` queues its `close`
event after the patch has detached the dialog (so a delegated `on:close` handler never hears
it), closes nested modals outer-first (so focus lands on the page), and lets a `beforetoggle`
handler change the tree while the runtime walks it. The widget instead asks the runtime
which patch root took its modal away, during the existing connect signal's abort. It looks
only inside recorded roots, follows a detached counterpart through any further recorded
replacements, and acts after the sweep, innermost first. A ref lookup during a patch reads
the current tree without using the ref cache or draining mutation records. Once all the
replacements are recorded, a patch that had such a lookup discards the warmed cache and
ends the removed elements' lives before wiring the rest of that patch. A later connect
then sees the new refs even before the observer has counted their changes. The observer
scans after the patch sets CSS variables and current nav links, then clears the recorded
roots as usual. If the successor is drawn open and has not connected at abort, the
dialog widget passes the opener on after it connects
([#1629 A ref-taking focus handler between overlapping dialog replacements in one patch loses the dialog's close](https://github.com/corten-run/corten/issues/1629)).
A dialog needs the drawn-state record made before connect, so a dialog a connect handler
just created cannot receive the old close. Duplicate ids are invalid; moving an
already-drawn dialog into a replacement
root to reuse the removed dialog's id is outside the widget's contract. An open redraw
carries the opener forward. A native close takes precedence over a forwarded one; a vetoed
open is not a native close. Focus goes to the recorded opener or its verified replacement
in the same removal sweep. Like native close, it does not follow an opener already lost
to an earlier patch. A location guard loses a live close while a navigation is pending,
and a page marker or document-wide id lookup can mistake unrelated same-page markup for
the replacement. Neither navigation nor
an arbitrary script removal is a patch. The pilot's workaround, replacing the closed
dialog with an empty element before each submit, is the per-page script this removes.

What it costs: the runtime is 386 bytes larger raw, 149 with gzip (15,069 to 15,218) and 124
with brotli (13,601 to 13,725), paid once a release by every user. A submit reads the
`closest` dialog or `<details>` around its control, once per one it is in (usually none),
into a set, and with no submitter looks the focused element up among the form's controls; a patch pays an argument passed down, and the test runs for the patch's own root
only, after the checks that already find the user changed it, as one `Set.has`. That patch work
is reasoned, not measured: a few calls where the root's state is already read.

The later widget close handoff adds 232 bytes raw, 98 gzip and 81 brotli to core (43,846 to
44,078 raw, 15,612 to 15,710 gzip, 14,100 to 14,181 brotli). The optional served
`ui.dialog.js` is 1,653 to 4,711 bytes raw, 714 to 1,691 gzip and 591 to 1,462 brotli
(up from 4,315 raw, 1,568 gzip and 1,353 brotli before the widget-only fixes).
Only a page that loads the widget normally opts in to the map. The patch records replaced
or removed roots, not all ids in the document; the removal sweep clears those records.
With no dialog or widget, 10,000 ids in Chromium took 0.0313 ms per sparse patch on both
builds (ranges 0.0250-0.0788 and 0.0238-0.1413 ms); whole redraws took 18.3 and 18.4 ms
(ranges 15.575-30.975 and 14.850-29.300 ms). The differences were smaller than run-to-run
variation; neither patch looked up every id for the hook.

Stands on: measured (minified core and served widget sizes, and the no-dialog patch timings
above); platform (a `<dialog>`'s and a `<details>`' open state is their
`open` attribute, which markup sets and closing removes, while a popover's shown state has no
attribute; the watchlist's dialog, `<details>` and live checks, and the UI Gallery's close,
focus and native-result checks, in Chromium, Firefox and WebKit);
reasoned (a submitter, or with none the focused control of the form or the form, outside the
element it asks for is the user asking for that element, and nothing else the runtime sees is; where it was is fixed by the press, not by
what the page became while the answer was on its way; the cost is a few calls in the cases it
changes);
value (a control pressed again that does nothing visible is wrong output, the README's conflict
order 1, correctness, above the bytes it costs, its 2; a server-drawn dialog opens from its
trigger without a per-page script or an attribute of Corten's own, README Value 5; the user's
open state still belongs to the client wherever they did not ask, README Value 8).

Revisit when: an app needs a form outside an element to redraw it without changing its open
state (a Refresh beside a sheet the user closed on purpose), which would call for a way to say
so; the platform gets markup for a shown popover, when an answer could ask for one; or a
press inside an element is found to ask for it open (a Show more in a `<details>` the user
folded), when the rule would need the submitter's intent rather than its place; a real app
needs native close semantics for a user-opened dialog or for a kept layout dialog updated in
place, or needs focus to follow an opener lost outside the sweep, which this replacement-only
widget does not address; or the platform provides a native close that can be observed by
an attached handler during replacement, so the widget's forwarding and the core lookup
can go.

Last checked: 2026-12-14, in Chromium 160, Firefox 162 and WebKit 27.2 (Playwright 1.66.0 on
Linux), closing a dialog removed `open`, opening details set it and `showPopover()` showed the
popover without adding an attribute;
2026-11-14, the smoke's dialog and `<details>` reopen checks failing with main's
runtime (`e59c32c28`, the checks as at `c264af2ac`) and passing on `bf1b2eaa2`, and its
in-flight and live checks passing on both, in Chromium 156.0.8078.4, Firefox 157.0 and WebKit
27.2 (Playwright 1.64.1); 2026-11-14, the runtime's size on `bf1b2eaa2` against `e59c32c28`;
2026-11-14, the press recorded where it was on `c1b7bce23`, the smoke's removed-button,
redrawn-dialog and form-first checks passing in Chromium 156.0.8078.4; 2026-11-14, the rule
narrowed to opening only on `6011ef751`: the runtime's size against `8f11b7b35`, and the
smoke's open-state checks, the one that keeps a dialog the user opened open among them,
passing in Chromium 156.0.8078.4, Firefox 157.0 and WebKit 27.2; 2026-11-14, the control of a
submit with no submitter read from focus, and `within` carried by a submit that waits for a
write: the smoke's Enter and `requestSubmit()` checks failing on `fef11cb38` and passing with
them, every open-state check passing, in Chromium 156.0.8078.4, Firefox 157.0 and WebKit 27.2,
and the runtime's size against `8f11b7b35`; 2026-11-14, the smoke's check of a submit that
waited for a write, its button moved outside the dialog by the write's answer, failing on
`fef11cb38` and passing on `50371f299`'s runtime, in the same three engines. 2026-11-18,
the widget close handoff at `9ce6fe5c9` against main `70dd920cc`: served bytes by Node 24's
zlib defaults once per build, and no-dialog patch time from 51 alternating pairs per case
in Chromium 156.0.8078.4 (sparse and whole redraws at 100, 2,000 and 10,000 ids). The gallery's
lost opener, same-id navigation, unrelated id reuse and two native close races failed
with `faa5ae1f8` in Chromium. A live patch during a pending navigation passed there, but
delivered no close with main `70dd920cc`.
The gallery's close checks passed with the handoff in Chromium 156.0.8078.4, Firefox 157.0
and WebKit 27.2 (Playwright 1.64.1). 2026-11-18, the gallery's vetoed-open, dialog-first
overlap and script-created same-id cases failed on `e4a97b811` and passed with the widget
fixes in the same three engines. The reverse overlap order passed on both. Core was
byte-identical to `e4a97b811`. 2026-11-18, with a focus handler that reads a ref, both
replacement orders lost the close and result on `e927c2463`. 2026-11-19, both orders pass with
direct ref reads during a patch, and those reads see current markup in Chromium 159, Firefox
159 and WebKit 27.2. In each engine, a later connect sees the old signal aborted and the
patch's CSS variables and current nav link applied, unlike on `ac87c5b03`. An overlapping
redraw that keeps the modal open still returns focus to the original opener on a later close.
In the same three engines, the warmed-ref smoke's later connect saw only the surviving ref on
`ed1ce4b21` and both the surviving and added refs after the cache reset.
