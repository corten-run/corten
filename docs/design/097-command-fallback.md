# <a id="choice-command-fallback"></a>**Where a browser has no Invoker Commands, a module does a button's dialog and popover commands, and only that browser loads it.**

[Back to the design index](../design.md#choices)

The guides open a dialog with `command="show-modal"` and `commandfor`, with no script. A
browser from before the feature (Chrome and Edge 135, Firefox 144, Safari 26.2) does nothing at
such a press and says nothing, so a confirm step behind one could not be reached
([#3677 A dialog button with command="show-modal" does nothing in a browser without Invoker Commands, and the runtime has no fallback](https://github.com/corten-run/corten/issues/3677)).
Both builds of the runtime test for `commandForElement` as they start and, without it, import
`js/commands.js`, served beside them (`/corten/{version}/commands.js`). It listens on the
window, so a button a patch adds needs nothing, and acts once every listener has had the click,
as the browser does, unless one prevented it. Its target first gets the `command` event, an app's
own command included, and may refuse it.

A popover's button is given the platform's own `popovertarget`, which every browser with
popovers has, when a pointer comes over it or it is clicked. Toggling the popover from the
click instead would open again the popover that the same press had just dismissed. The popover
gets the `command` event too, and refusing it prevents the click. A button that stops naming
that command or that popover loses the `popovertarget` again. A `popovertarget` in the
page's markup is the page's own fallback, and stays.

Not chosen: the code in the runtime itself, which every page would load for browsers that are
leaving; and saying in the guide which browsers the pattern needs, which leaves each app to
write this listener and later remove it.

Limits: a press before the module has arrived does nothing, as before. The command runs in a
task just after the click, not at its end, since a script has no later moment in it that a
stopped click also reaches. A popover's `command` event comes before the page's click listeners,
not after them, since `popovertarget` runs as the click ends; so a click listener that changes
which popover the button names, or whether it names one, changes the next press and not this
one. A script that puts its own `popovertarget` on a button that has the module's must set the
attribute, not the property, and `popovertargetaction` with it; and a copy it makes of such a
button (`cloneNode`) opens nothing until it drops the empty `popovertarget`, so copy it from a
`<template>`. A button in a closed shadow root is not seen. The service worker does not fetch the
module at install, since most browsers never need it. An MCP App's view can fetch no module, so
it has the browser's own commands or none.

Stands on: platform (the browser versions above; `popovertarget` runs after the click, and a
press on such a button does not dismiss its popover first); measured (the check adds 81 bytes to
each build, about 31 with brotli to the whole runtime and 37 to `handlers.js`); bet (enough
visitors have such a browser: caniuse put support at 87.04% of use in November 2026); value
(HTML that works on its own, Values 3, and removed once the platform catches up, Values 2).

Revisit when: a page Corten serves can no longer be opened by a browser without
`commandForElement`, or caniuse puts Invoker Commands above 97% of use: then the module, its
route and the check go.

Last checked: 2026-12-24, with `scripts/smoke/commands.mjs` in Chromium 161.0.8219.4, Firefox
162.0.1 and WebKit 27.2 with the commands taken away, and by hand in engines that never had them:
Chromium 133.0.6943.16, Firefox 134.0 and WebKit 18.2 (Playwright 1.50.1).
