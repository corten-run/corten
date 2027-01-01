# <a id="choice-prefixed-classes"></a>**Component CSS is scoped by prefixing its classes, not with `@scope`.**

[Back to the design index](../design.md#choices)

A prefixed class
(`.offer-list__row`) matches nothing an app's global stylesheet or another component wrote, so
a component looks the same on every page; with `@scope`, the class stays `.row` and any
global `.row` rule still applies to it. A donut limit at nested components would also need every
component's root marked (`data-scope` marks only those with refs, kept state or an explicit
`root`), and a scoped selector competes on specificity and proximity where a prefixed
class is one class. The typed class constants do not depend on the prefix. The macro would
emit `@scope` when it gives the same isolation from global rules, at the same specificity.

Stands on: platform (`@scope` leaves a global rule for the same class applying, and a scoped
selector competes on specificity and proximity); reasoned (a prefixed class matches nothing
another stylesheet wrote).

Revisit when: the macro can emit `@scope`, or another CSS feature, that keeps global rules out of
a component at one class's specificity.

Last checked: 2026-12-14, in Chromium 160, Firefox 162 and WebKit 27.2 (Playwright 1.66.0 on
Linux), inside `@scope` a button kept a global rule's color alongside the scoped rule's weight;
2026-11-06, a global rule's other properties applying inside `@scope`, probed in
Chromium 156, Firefox 157 and WebKit 27.2.
