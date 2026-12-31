# <a id="choice-local-date-time"></a>**A date and time a visitor enters is a time on their clock, `LocalDateTime`, read in the zone its form was drawn in, which the form carries back (`DrawZone` draws it, `FormZone` is what the post reads); a time the clocks skip or repeat is read as Temporal's default (`compatible`) reads it.**

[Back to the design index](../design.md#choices)

`<input type="datetime-local">` sends what the visitor's clock read
(`2026-11-13T14:05`), with no offset. Corten wrote an instant in the visitor's zone
(`t.date_time`) but read none back, so an app took the field as a `String`, parsed it, and found
the instant with `Zone::offset`, whose offset is the instant's, the one being found: each app
corrected its own guess and decided on its own what a time the clocks skip or repeat means, and
one that got it wrong stored the wrong instant
([#1421 A datetime-local field has no typed reader: each app parses the visitor's local time and resolves its zone offset itself](https://github.com/corten-run/corten/issues/1421)).
Now `corten::i18n::LocalDateTime` reads and writes HTML's local date and time syntax, and an
`Entry<LocalDateTime>` field keeps the text as sent, as `Entry<u32>` does. A
`LocalDateTime` is not an instant (no `Into<SystemTime>`, not a `DateValue`), so a clock
reading is not written or stored as one without its zone (a `compile_fail` example on the
type). `Entry` holds a sealed `EntryValue` (a number, a `Day`, a `TimeOfDay` or a
`LocalDateTime`, a `compile_fail` example for an app's own) rather than numbers alone, so `<input type="date">`
became `Entry<Day>` at no further cost, and `day.start(zone)` is where a picked day begins
(the first instant its clock reads the day: its midnight, or, where the clocks skip midnight,
the change; `day.start(&input.zone)` in a form that carries its zone); `day.midnight_utc()`, the same as `day.start(Utc)`, is deprecated for it.

A time that names no day, such as a shop's opening hour, is a `TimeOfDay`. It reads and writes
what an `<input type="time">` holds, so a form takes one as `Entry<TimeOfDay>`, and
`t.time(time, style)` writes it in the reader's locale. It is no more an instant than a
`LocalDateTime` is (no `Into<SystemTime>`, not a `DateValue`, a `compile_fail` example on the
type), and only it is written without a zone: `t.time` writes an instant with one, as before,
and there is no style that leaves it out, so a page cannot show an instant's time and drop the
zone it is in. The two zone-free patterns are the locale's own, written by the generator and
checked against `Intl` with the rest: cutting the zone off the pattern with one is wrong where
the zone comes first (`zh`) or the time is itself written another way beside it (`ko`, `th`,
`fr-BE`). `Day::weekday()` is a day's `Weekday`, and `WeekdayStyle` writes it in the locale,
alone or with the month and day.

The zone a form is read in is the one it was drawn in, and the form carries it. `req.zone()`
is not the same across the two requests: it is UTC on a browser's first page, which loads the
script that reports the zone, and in a `Public` page, and the visitor's zone on the post after
it. A form drawn on the first page and read in the post's zone would store its time moved by
the visitor's offset, with no error. So a page draws in a `DrawZone`, made from the request's
zone (`DrawZone::from(req.zone())`), from `Utc` or an `Offset`, or, for a form drawn again
after a refused post, from the zone that post sent (`DrawZone::from(&input.zone)`), so a time
typed under `UTC` is not shown again as another zone's. It writes the hidden input
(`zone.field(f.zone)`), the zone's name (`zone.name()`) and an instant as the input's
`value` (`zone.local(at)`) or its `min` and `max` (`zone.min(at)`, `zone.max(at)`), the only
public ways to, so the three come from one zone. The post reads the hidden input as a typed `FormZone` field (a 422 naming it when it is
missing or names no zone, as any typed field a page writes itself). What the compiler checks,
each with a `compile_fail` example: `Entry::at` and `LocalDateTime::at` take only a
`FormZone`, so neither `req.zone()` nor a `DrawZone` reads a posted time; a `FormZone` has no
constructor but its `Deserialize`, so it is made only from what a client sent (a form, a
query, JSON) and `FormZone::from(req.zone())` does not compile; and
`field` takes only a `FormZone` field's name. What it does not check: that the form draws the
hidden input at all (a form without it compiles, and its post is a 422), that a page draws the
input and the times from the same `DrawZone`, and that a form drawn again is drawn in the
posted zone rather than the request's. The zone is sent as a name that already exists: a tz
database name (`America/Chicago`, `UTC`) or an offset (`-06:00`, to the minute and less than a
day, so an `Offset` of a day or more is drawn as `±23:59`), one way for each zone: UTC is sent
as `UTC`, and `+00:00` or `-00:00` is refused.

Without JavaScript the browser never reports its zone, so the form is drawn and read in UTC.
The answer is to say so: the page shows `zone.name()` with the field (the guide's example draws
it in the label), so a visitor types a time in the zone the page states, the form works as
plain HTML, posts with no script, and reads back what the visitor saw (Value 3, HTML that works
on its own). That holds only for a page that draws the name, which Corten cannot check; the
guide, the skill and the types' documentation draw it. A browser with JavaScript gets the same on its first
page and its own zone from the next. A `Public` page is the same for everyone, so it draws in
`DrawZone::from(Utc)` (`req.zone()` there is UTC too, and a debug build warns each time a
`Public` answer reads it). Drawing in UTC and saying nothing would store a visitor's `14:05` as
UTC's; guessing a zone (from the language, the address) would store it in a zone the visitor
was never shown.

A skipped time (`02:30` on the morning the clocks go from 2 to 3) moves forward by the gap,
and a repeated one (`01:30` on the night they go back) is the earlier instant. That is
Temporal's default disambiguation, `compatible`, which its documentation says is what legacy
`Date` does, and RFC 5545 (iCalendar) section 3.3.5 prescribes the same: the first
occurrence of a repeated time, and a skipped time read at the UTC offset before the gap. A
day's start is not a typed time: `day.start(zone)` is the first instant whose clock reads the
day, as Temporal's `startOfDay` (its spec's `GetStartOfDay`) gives it: the earlier midnight
where midnight repeats, and where the clocks skip midnight, the change itself. Reading `00:00`
as a typed time gives the same where a gap begins at midnight, but where one starts the day
before and crosses midnight (Toronto's clocks went from `23:30` to `00:30` at
1919-03-31T04:30Z) it moves `00:00` forward to `01:00`, and a query from it would leave out
the day's first half hour; so where the clock shows a later time than midnight at the instant
`00:00` reads as, `day.start` searches back across the gap for the change. So an instant in the second of two repeated hours, drawn and sent back
unchanged, reads as the first: the form carries the zone, not the instant. Every instant a form
draws, the stored `value`, the `min` and the `max`, is rounded down to the minute
(`floor_minute`): an input counts its steps from its `min`, so one with seconds is off every
step and the browser would not send the form, and rounding all of them down keeps their order,
so a stored time in the same minute as its `min` is not drawn before it. Where the clocks go
back, a later instant reads earlier on the clock (`01:45` before the change, `01:30` after
it), so a `min` drawn at its own reading can be after the value of a later instant, and a
`max` before the value of an earlier one; `zone.min(at)` draws at the smaller of the offsets
at `at` and a day after it, and `zone.max(at)` at the larger of those at `at` and a day before
it, so the bounds hold every value drawn between them, an hour wider near the change. An edit
form reads
the field with `Entry::at_keeping(&input.zone, stored)`, which is the stored instant when the
field comes back equal to the value drawn from it, so an unchanged field keeps its seconds and
its offset in a repeated hour (Temporal's `ZonedDateTime.with` keeps the offset an edit started
from, `offset: 'prefer'`, for the same reason). The input then allows the part of a minute
before a `min` with seconds, and a time the clocks skip or repeat near a bound reads outside
it, so the handler's comparison stays the check. Reading asks the zone only for its offset
(`Zone::known_offset`, `Zone::offset` with `None` where the zone's rules end, as jiff's range
does late on 9999-12-30 UTC), a day before and a day after the time and at the two instants
those give, so
it works for every zone a form is drawn in (`Utc`, an `Offset`, `req.zone()`'s `Visitor`)
without the `zones` feature and adds no dependency; a zone whose offset changed twice within
two days would be read with the outer two; where the platform has no instant a day away (its
first and last days), the nearest instant it has stands in, so `day.start(Utc)` is midnight
UTC on every day the platform has. A time whose instant is past a zone's rules is refused
(drawn as nothing, read as `None`, the field's message) rather than taken at UTC's offset,
which `Visitor::offset` gives there for a written date. `Visitor::known_offset` gives Jiff the
original timestamp: since 0.2.41, TZif transition lookup uses the second that contains the
instant, even for a fractional timestamp before 1970. The Toronto regression test checks
the offset a millisecond before the 1919 transition and at the transition. A test reads every
zone in the bundled tz database around every change of offset from 1970 to 2040, compares each
reading with jiff's `compatible()`, which finds the candidates in the database itself, fails if any zone
changes its offset twice within two days, checks that a `min` and a `max` drawn around each
change hold every value drawn between them, and checks that each zone is sent by a name a
`FormZone` reads back. Another reads every zone from its first change (its local mean time,
before 1900 for most) to 2040, where some zones do change twice within two days, and checks
the start of the day before, of and after each change against Temporal's start of day, the
earlier midnight or, where midnight is skipped, the change jiff finds in the database.

Not chosen: reading a day's `00:00` as a typed time for `day.start`, which this Choice did
before: it dropped the start of a day whose gap crosses midnight (Toronto, 1919-03-31). Reading in the request's zone (`req.zone()`) with no zone in the form, which this
Choice first did: it is right only when the draw and the post have the same zone, which a
first page and its post do not. One type for the zone drawn and the zone posted, which this
Choice did next: it had to be made from `req.zone()` to draw, so a post could make one from
`req.zone()` too and read in it, and `LocalDateTime::at` took any zone; two types leave the
post only the zone it was sent. Rounding a `min` up to the minute, which this Choice did next:
a stored time in the same minute as its `min` (a few seconds after a listing) was drawn before
it, and the browser would not send the form, even with only another field changed. Keeping
the stored instant by a comparison each handler wrote, which this Choice showed before
`at_keeping`: a handler that left it out lost the stored seconds and, in a repeated hour, moved
an unchanged time by an hour. Drawing a `min` and a `max` at their own readings, which this
Choice did next: where the clocks go back they could be out of order with the stored value,
and the browser would not send the form unchanged. Finding the instant of the change to draw
the bounds exactly: it asks the zone for its offset some thirty times where a day either side
is two, and only near a change does it draw tighter bounds than the handler checks anyway.
Taking a zone's offset past its database's range as UTC's, as reading did before: a time in
the year 9999 was read and drawn in UTC under the zone's name. Carrying the drawn instant or each field's offset instead of
the zone: a visitor who changes the time across a change of the clocks would be read at the
offset of a time they did not pick. Reading or writing in the zone Corten writes dates in
while it renders (`App::zoned_dates`), so a component would draw an input from an instant with
no zone, as `t.date_time` does: the handler reads the form before any render, outside that
zone. Asking the visitor for their zone in the form (a `<select>` of zones): an app can, and the
zone it posts is a `FormZone` then; most forms have no room for it. Temporal's other answers
(`earlier`, `later`, `reject`) as options: one answer is one way to do it, and no app has asked
which of two `01:30`s a visitor meant. A `TimeStyle` without the zone, for an instant: a time
whose reader cannot tell which zone it is in. Reading a day and a `TimeOfDay` from two inputs
into one instant: an app with a date and a time posts one `datetime-local`. A `Bounds` for times (`min`, `max` and
`step` written once for the input and the handler): a time's bounds are mostly instants known
only at the request (now, when a listing went up), so the handler compares the instants.
`Serialize` and JSON for `LocalDateTime`: an API sends an instant with its offset (RFC 3339,
`parse_timestamp`); it is read from text (`Deserialize`) only as a form's or a query's field.

Stands on: platform (the HTML standard's valid local date and time string, `T` or a space
between a date and a time of `HH:MM` with optional seconds and one to three fraction digits,
its valid normalized form, which an `<input type="datetime-local">`'s value sanitization
gives and its picker sets, and its step base, `min` before `value`, with a step of 60 seconds
by default and a step scale factor of 1000 milliseconds; Temporal's
`disambiguation: "compatible"`, `earlier` for a repeated time and `later` for a skipped one
(its spec's `DisambiguatePossibleEpochNanoseconds`), its start of a day (`startOfDay`,
`GetStartOfDay`: the first valid wall-clock time of the date), and its time zone identifiers, a tz
database name (`America/Chicago`, `UTC`) or an offset to the minute written `±HH:MM`
(RFC 3339's `time-numoffset`), which a browser's reported zone is one of and a `FormZone` is
sent as;
RFC 5545 section 3.3.5; Jiff 1.1.1 and its bundled IANA tz database (`jiff-tzdb` 1.0.0,
tzdb 2026f in the workspace lock), whose `compatible()` is checked against `at` in
`every_change_in_every_zone_reads_as_temporal_compatible_reads_it`;
a browser reports its zone only from a script, so `req.zone()` is UTC before the first page's
script runs and without one (`App::client_zone`)); reasoned (a zone whose offset changes at
most once in any two days has, for a time on its clock, its candidates at the time minus the
offset a day before or a day after, and a time the clock skips has neither, so both reads are
exact; a form read in the zone it was drawn in reads back what the visitor saw, whichever
request drew it; a clock reading that is no `Into<SystemTime>` and no `DateValue` cannot reach
`t.date` or a field typed as an instant, and a reader that takes only a type with no
constructor but deserializing what a client sent cannot be given the request's zone; rounding
every instant a form draws down keeps their order, and a clock read at the smaller of two
offsets a day apart is no later than it reads at any instant in that day, where the zone
changes its offset at most once); measured (callgrind, instructions a request, by
`tests::what_a_date_and_time_field_costs` in the lib's release test binary with all features
on `939be002f`: 1,200 and 200 requests through the router with `oneshot` from a browser that
reported America/Chicago, the difference over 1,000, three rounds alternating the eight cases,
medians with every round within 2 instructions of them; the baseline is the same page and post
with the times and the zone as text the app does not read: drawing the form, the zone's hidden
input and name and a `datetime-local` with `value`, `min` and `max`, 29,382 against 25,280,
+4,102 (16%); reading a post sent unchanged, which `at_keeping` keeps without resolving a
time, 29,607 against 27,788, +1,819 (6.5%); a post changed by a minute, resolved in the posted
zone, 30,616, +2,828 (10%); and one changed to a time the clocks skip (2027-03-14T02:30 in
Chicago), resolved across the gap, 30,862, +3,074 (11%). Only a page that draws such a field
and a post that reads one pay it: no other page or form calls these. Correctness comes before
speed (README, Values), and the cost buys a time read in the zone it was typed in, with the
browser's own bounds and validation, no dependency and no client script); value (a standard's
answer before one of Corten's, HTML that works on its own, a mistake the compiler can catch
is a compile error, one way to do each thing and a small surface: Values 2, 3, 4, 5 and 6).

Revisit when: an app needs to ask a visitor which of two repeated times they meant, or to
refuse a skipped one; the tz database gives a zone two
changes of offset within two days (the all-zones test fails after a jiff-tzdb update); the
runtime can redraw a first page's dates and times in the zone it reports, so a first page
need not be in UTC; a way appears to tie a form's hidden zone input to its time fields at
compile time (a form type that draws both); an app needs a time to the second in a form
(`step` under a minute), which drawing to the minute would cut; or an app repeats the same
instant bounds check on many forms, when a `Bounds` for times would earn its place.

Last checked: 2026-12-23, on `17fd4f370d`, `TimeOfDay`'s two patterns and `WeekdayStyle`'s four
against `Intl` for every locale in `scripts/locale-data.mjs`; 2026-12-16, `i18n/local.rs` at `bc8818d14f` against Jiff 1.1.1:
`compatible()` still chooses the earlier instant in a fold and moves forward across
a gap. The POSIX rules that find those transitions across year boundaries changed,
not the bundled database;
2026-12-14, in Chromium 160, Firefox 162 and WebKit 27.2 (Playwright 1.66.0 on
Linux), a `datetime-local` input normalized a space to `T` and dropped zero seconds. One second
past the minute missed the default step, then matched with that value as `min`;
2026-11-15, the HTML standard's local dates and times microsyntax, its
`datetime-local` state and its step base (Living Standard, last updated 14 November 2026),
Temporal's `ZonedDateTime` documentation for `disambiguation` and its spec's
`DisambiguatePossibleEpochNanoseconds`, and RFC 5545 section 3.3.5, read that day, against
`1c72b0379`; 2026-11-16, the HTML standard's step scale factor and default step for
`datetime-local` and Temporal's `ZonedDateTime` documentation for time zone identifiers, read
that day and checked against the `FormZone` reader at `5f2b8cb8a` (the split into `DrawZone`
and `FormZone`), with jiff 0.2.38 and jiff-tzdb 0.1.9 (`Cargo.lock`), and the all-zones test
passing on `5f2b8cb8a`; 2026-11-16, the `FormZone` reader refusing `+00:00` and `-00:00`,
`Entry::at_keeping`, the drawn `min` and `value` in one minute, a day's start on the platform's
first and last days, and the all-zones test with its `FormZone` round trip, passing on
`12794f3ff`; 2026-11-16, jiff 0.2.38's `Timestamp::MAX` (its documentation read that day), a
time past it refused in a tz database zone, `zone.min` and `zone.max` holding an unchanged value
where the clocks go back, `LocalDateTime::at`'s `compile_fail` doctests, and the all-zones
test with its `min` and `max` check, passing on `e9c2ce45e`; 2026-11-17, Temporal's
`GetStartOfDay` in its spec (read that day), Toronto's 1919-03-31 change in the bundled
database, and `day.start` against Temporal's start of day around every change in every zone
from its first, with `Visitor::known_offset` asking jiff at the second an instant is in,
passing on `591222898`; 2026-11-17, the measured costs above, counted on `939be002f`;
2026-11-19, both all-zones comparisons and the `Timestamp::MAX` range test passing in CI
with Jiff 1.0.0 and jiff-tzdb 1.0.0 (tzdb 2026f) on `ecd649c69`.
