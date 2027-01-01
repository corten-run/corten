# <a id="choice-handler-on-any-element"></a>**Behavior is a handler on any element, not a custom element per component; styles are prefixed classes, not shadow DOM.**

[Back to the design index](../design.md#choices)

A custom element does not need hydration (the browser
upgrades the server's HTML in place), but behavior often belongs on an element whose parent
takes only certain children, and a wrapper there is moved or breaks its parent: an `<x-row>`
in a `<tbody>` is moved out of the table, and an `<x-sum>` around a `<summary>` hides the
app's summary until its `<details>` opens, showing the browser's own label in its place
(measured in Chromium 160, Firefox 162 and WebKit 27.2, the engines the repository's
Playwright runs). The standard's answer, a customized built-in (`<tr is="x-row">`), does not
run in WebKit, whose standards position opposes it. Elsewhere a wrapper still changes the DOM
([Choice 16](016-looks-are-classes.md)), each element would be a class instance where a handler is a function ([Choice 4](004-plain-functions.md)),
and an element's attributes are strings the compiler does not see, where a handler call is
checked at the markup ([Choice 5](005-handlers-checked-where-called.md)). Shadow DOM would keep a kit look's classes, the app's global
rules and the token utility classes out of the component (custom properties, so token values,
still reach in), hide its ids from the patches that find their targets by id, and leave its
fields out of the outer `<form>` unless the element is form-associated through
`ElementInternals`, which needs script (Values 3). Corten uses a custom element where the
behavior is the element's own rather than its markup's: `<corten-live>` holds a connection,
shows its state on itself (`status`, `stale-since`) and announces it with `corten-status`,
while the fragments it receives are patched into the page by id. An app can still render a
library's custom elements with `html!`, which takes a hyphenated tag (`sl-button`). Customized
built-ins in every engine would remove the reasons about where an element may stand and about
a wrapper, since the element is the built-in itself; a component would still be a class
instance per element whose attributes the compiler cannot check, so behavior moves to the
standard only when one attaches it without a class instance per element and with attributes
the compiler can check. Shadow DOM would fit a component that wants none of the app's styles,
ids or form, which none of Corten's do.

Stands on: platform (probed in Chromium 160, Firefox 162 and WebKit 27.2: the parser moves an
`<x-row>` out of a `<tbody>`, and a wrapper around a `<summary>` hides it; WebKit does not run
customized built-ins); reasoned (a class instance per element, and attributes the compiler cannot
check, [Choice 4](004-plain-functions.md) and [Choice 5](005-handlers-checked-where-called.md)).

Revisit when: a standard attaches behavior to any element without a class instance per element
and with attributes the compiler can check. Customized built-ins in every engine would answer
only where an element may stand.

Last checked: 2026-12-14, in Chromium 160, Firefox 162 and WebKit 27.2 (Playwright 1.66.0 on
Linux), the parser moved `<x-row>` outside the table and a wrapped summary stayed hidden until its
details opened. Only Chromium and Firefox upgraded a `<tr is="x-built">` through
`customElements.define` with `extends: "tr"`;
2026-11-06, the `<x-row>` moved out of a `<tbody>`, the wrapped `<summary>` hidden
until its `<details>` opens, and a customized built-in running in Chromium and Firefox but not
WebKit, probed in Chromium 156, Firefox 157 and WebKit 27.2.
