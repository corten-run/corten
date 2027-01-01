# <a id="choice-custom-media-breakpoints"></a>**A component names a breakpoint as Media Queries 5's custom media does, and the app writes its width when it starts.**

[Back to the design index](../design.md#choices)

A component's `@media (--sm)` and `@media not (--sm)` are the
standard's syntax, so the name reads as CSS and moves to the browser's own custom media unchanged.
No engine reads it by default yet (Firefox reads `@custom-media` only behind
`layout.css.custom-media.enabled`), so the name cannot reach the browser as written. The macro
cannot write the width either: a component is compiled without the app's token files, and a kit's
components may sit in a crate several apps share, each with its own theme. So the macro records
where each name stands, and `Assets` writes `(min-width:<width>)` from the breakpoints of the
token files in `App::components`, the ones the `md:` utility classes already use, when the app
starts; a request serves the written stylesheet. A name with no width stops the app, as an
undeclared `var()` does. A component does not define one (`@custom-media` does not compile),
since a component that set its own width would switch apart from the theme. A custom property
(`var(--sm)`) is not an answer: a media query does not read custom properties. When browsers read
custom media, the app writes the token file's widths as `@custom-media` rules and serves the
names as written. A breakpoint may name another (`"wide": "{md}"`), so a stylesheet several apps
share names a role and each theme points it at one of its widths, rather than each app editing
its copy or renaming its own breakpoints. It borrows the braces of a Design Tokens reference but
not its path: breakpoints are Corten's extension, not tokens, so `{md}` names a breakpoint, and
the format's `{group.token}` path would name a token that does not exist.

Stands on: platform (no engine reads custom media by default; Firefox reads `@custom-media` only
behind `layout.css.custom-media.enabled`, and a media query cannot read a custom property);
reasoned (a component compiles without the app's token files, and a kit's crate serves several
themes, so only the app knows the widths); value (the standard's syntax, Values 2).

Revisit when: browsers read `@custom-media`; the app then writes the token files' widths as rules
and serves the names as written.

Last checked: 2026-12-14, in Chromium 160, Firefox 162 and WebKit 27.2 (Playwright 1.66.0 on
Linux), neither `@custom-media` nor `var()` in a width query matched by default. The custom media
query matched in Firefox with `layout.css.custom-media.enabled`;
2026-11-06, `@custom-media` ignored by default and read in Firefox with
`layout.css.custom-media.enabled`, and `var()` ignored in a media query, probed in Chromium 156,
Firefox 157 and WebKit 27.2.
