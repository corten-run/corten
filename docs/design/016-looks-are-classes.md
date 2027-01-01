# <a id="choice-looks-are-classes"></a>**A look is classes on the app's element, not an element around it.**

[Back to the design index](../design.md#choices)

A component that only
styles an element the app writes (a button, a field, a card, a badge) returns
`impl ClassList`: `<button type="submit" class={Button { variant, size }}>`. Wrapping the
element instead (`<Button><button>..</button></Button>`, with `display: contents` so it takes
no box) changes the DOM though not the layout: a script's `parentElement`, a `:first-child`
or `> button` rule and a `<summary>` that must be its `<details>`' first child all see the
wrapper, and a wrapper's own element (a `<div>` card) cannot be the page's `<section>`, `<li>`
or patch target. A look has no markup, so it has no script, refs or view; a component that
draws structure or carries semantics (`Alert`'s role, a `<label>` around a control, `Table`'s
scrolling box) renders its element. A kit component that
styles a corten-ui widget (`Tabs` around `TabGroup`) wraps it, since the widget, not the app,
writes the elements it styles; a widget whose one element the app styles takes a `class`
instead (`CopyButton`).

Stands on: reasoned (a wrapper changes the DOM that a script, a selector and a `<summary>`'s
place see, even with `display: contents`).

Revisit when: two or more of the examples write the same markup around one look's element, which
shows that a component rendering its element is wanted there. No platform change in sight would
reopen it, since the DOM's shape is the reason.

Last checked: 2026-12-14, in Chromium 160, Firefox 162 and WebKit 27.2 (Playwright 1.66.0 on
Linux), a `display: contents` wrapper still broke `ul > button` and hid a wrapped summary until
its details opened;
2026-11-06, a wrapper with `display: contents` still the button's parent for
`ul > button` and still hiding a `<summary>`, probed in Chromium 156, Firefox 157 and
WebKit 27.2.
