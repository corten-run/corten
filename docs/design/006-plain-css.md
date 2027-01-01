# <a id="choice-plain-css"></a>**Plain CSS files, scoped by the compiler, not utility classes or CSS-in-Rust.**

[Back to the design index](../design.md#choices)

Utility
frameworks put unchecked strings in every view and need a scanner and a build step; CSS in
Rust needs inline styles the CSP blocks, or a runtime. A CSS file per component keeps the
language designers know, and the macro makes its class names typed. Tokens cover the
one-off values (spacing, direction per breakpoint) utilities are good at. A value drawn from
data is a custom property the component's file registers (`@property`), set from markup as a
typed number with a unit (`style={FILL.pct(42.0)}`): a full page carries them in one style
block allowed by its hash (one header source, no nonce, so a cached page stays the same bytes,
where a hash per style attribute would be one header source per value), and the runtime sets
a patch's through the CSSOM, since a document keeps the policy it loaded with. The compiler
and startup check use one dependency-free CSS Syntax Level 3 tokenizer; policy and the
boundaries of the checks are in [Limit 9](../design.md#limit-stylesheet-support).

Stands on: bet (a CSS file per component and the typed token utilities are quick enough for the
one-off values utility classes are good at, spacing and direction per breakpoint, so apps do not
want a utility class for everything); platform (the CSP blocks inline `style=`, and `@property`
registers a typed custom property); platform (CSS tokenizer boundaries distinguish comments
from whitespace and keep URL payloads out of selectors and declarations, so both checks can
use those same boundaries); reasoned (an untyped utility class is a string in a view the
compiler cannot check without a scanner and a build step); value (typed class names, Values 4).

Revisit when: apps built on Corten ask for, or write their own, utility classes beyond the typed
token utilities, putting spacing, layout and type in views rather than in component files; or a
CSP can allow values set from markup without a header source for each.

Last checked: 2026-12-14, in Chromium 160, Firefox 162 and WebKit 27.2 (Playwright 1.66.0 on
Linux), `style-src 'self'` blocked an inline style and an invalid `@property` value fell back to
its registered initial value. All 79 `scripts/lib/css-scan.mjs` cases passed, with Firefox now keeping
the two declarations with a brace-wrapped `var()` name as WebKit does;
2026-11-18, CSS rule, declaration and priority boundaries in the shared
stylesheet fixture against constructed and external sheets in Chromium 159, Firefox 159
and WebKit 27.2.
The CSP refusing an inline `style=` and `@property` registering a type were probed on
2026-11-06 in Chromium 156, Firefox 157 and WebKit 27.2.
