# <a id="choice-api-security-headers"></a>**An API answer omits framing and referrer headers that need not repeat the browser's policy.**

[Back to the design index](../design.md#choices)

A staged API answer (also an early staged Host refusal such as `421`) has no nonce. It
keeps `default-src 'none'; frame-ancestors 'none'`, `nosniff`, the app's opener policy,
and HSTS when configured. Cache and `Vary` are settled as before. Enforced
`frame-ancestors` denies framing on its own; with a report-only CSP, `X-Frame-Options: DENY`
remains because reporting alone cannot deny framing. A relay that brings its own enforced CSP
under report-only also gets a separate, enforced `frame-ancestors 'none'` beside it, and keeps
`DENY`. Omitting `Referrer-Policy: strict-origin-when-cross-origin` gives the same policy in a
browser that uses the spec default for the document, even if a handler returns HTML or SVG.
A redirect with no line keeps the incoming request's policy for the next hop; a scope or
handler can still set a policy there. An API sends a stricter scope policy, and a handler's
explicit policy is still held to the scope's. Pages keep their existing headers; unstaged
answers keep their own rules ([Choice 28](028-fixed-stages.md)). An app whose policy says
`Policy::without_security_headers` sends none of these lines, on pages or API answers, and HSTS only
under `hsts`: the app's choice for one no browser loads as a page, not a default
([Choice 85](085-header-opt-outs.md)).

The omission trades away a legacy fallback. Engines that read
[`X-Frame-Options`](https://caniuse.com/mdn-http_headers_x-frame-options) but not enforced
[`frame-ancestors`](https://caniuse.com/mdn-http_headers_content-security-policy_frame-ancestors)
can now frame an API answer without the fallback: IE 8–11 (IE 6–7 read neither), Edge 12–14,
Chrome 4–39, Firefox 4–32 and Safari 4–9.1. Edge's [IE mode](https://learn.microsoft.com/en-us/deployedge/edge-ie-mode)
uses IE11's engine for sites configured to use that mode. This matters for clickjacking when
a handler serves HTML, not for ordinary JSON or text. Browsers with a looser default can send
more of an API document's URL on a cross-origin request or link click: the
[browser compatibility data](https://raw.githubusercontent.com/mdn/browser-compat-data/main/http/headers/Referrer-Policy.json)
dates the switch to the spec default to Chrome and Chromium Edge 85, Firefox 87, and Safari 15.

Stands on: platform (the [HTML Standard's X-Frame-Options processing](https://html.spec.whatwg.org/multipage/speculative-loading.html#the-x-frame-options-header)
and [CSP Level 3 §6.4.2.2](https://www.w3.org/TR/CSP3/#frame-ancestors-and-frame-options)
give precedence to enforced `frame-ancestors`, not report-only; [Referrer Policy's empty
policy](https://w3c.github.io/webappsec-referrer-policy/#referrer-policy-empty-string) falls back
to [the default](https://w3c.github.io/webappsec-referrer-policy/#default-referrer-policy),
`strict-origin-when-cross-origin`, when no policy is set; [Fetch's HTTP-redirect fetch](https://fetch.spec.whatwg.org/#http-redirect-fetch)
applies a redirect's referrer policy when it supplies one).

Revisit when: a supported browser (the Playwright Chromium, Firefox and WebKit builds in
[Limit 10](../design.md#limit-tested-browsers) for this Choice) enforces `X-Frame-Options` but not
`frame-ancestors`, or uses a different default referrer policy. Revisit also if Corten adds
support for a browser with either difference.

Last checked: 2026-12-14, in Chromium 160, Firefox 162 and WebKit 27.2 (Playwright 1.66.0 on
Linux), each engine refused a cross-origin frame under `frame-ancestors 'none'` alone and
under `X-Frame-Options: DENY` alone, and with no referrer policy set sent only the origin
cross-origin and the full URL same-origin (loopback HTTP, so not the HTTPS-to-HTTP case);
2026-12-10, the framing and referrer rules, the browser compatibility sources
above, and the API answer before the change at `628589f586`.
