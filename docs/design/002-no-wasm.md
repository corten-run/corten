# <a id="choice-no-wasm"></a>**No WASM.**

[Back to the design index](../design.md#choices)

Hydrating a WASM app costs hundreds of kilobytes before the page responds; the
server already has the HTML, so the browser only needs behavior where there is behavior.

Stands on: measured (the [browser table](../performance.md#in-the-browser), median of 10 cold loads each: Leptos's item page
loads 305 KB of WASM and is interactive on a phone in 1,926 ms, Corten's in 468 ms); reasoned
(the server already sends the HTML, so the browser needs only the behavior).

Revisit when: a page's behavior compiled to WASM loads in fewer bytes and is interactive sooner
than the same behavior in JavaScript, measured as the browser table measures, without hydrating
what the server drew.

Last checked: 2026-11-07, round r16's Chromium browser pass, on `eea6adb`.
