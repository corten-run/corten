# <a id="choice-locale-in-url"></a>**A page's locale is negotiated from `Accept-Language` unless its URL names one, and a shared page names one.**

[Back to the design index](../design.md#choices)

Negotiation with `Vary: accept-language` is HTTP's own (RFC 9110, 12.5.4)
and right for a page that is one person's. A shared cache keys it on the raw header: one copy
per browser's string (`en-US,en;q=0.9` and `en` are two of the same English page) where it
honors `Vary`, which CloudFront's guide warns of, and one language for everyone where it does
not; Cloudflare keeps one per locale only under a rule that normalizes the header. CDN
guidance and other frameworks (Next.js's locale paths, Django's `i18n_patterns`) put the
locale in the URL, so the URL is the key. So a route takes it as a field,
`corten::i18n::Locale<Msg>`, read only as a tag `messages!` lists, and the handler gives it to
`req.set_locale`: `req.t()`, `req.lang()` and the error page follow it, the answer does not
vary on `Accept-Language`, and the locale is part of the page's shell key, since the layout
around `<main>` is in it. The field is a type of its own rather than the messages type, which
would need `Display` to be written in a URL and would then render as its tag wherever a view
wrote `{t}` by mistake. The tag reads only as `messages!` lists it, so a page has one URL per
locale, and as any path parameter that does not read, another is a 400 (so a route at `/{lang}`
answers 400 for a one-segment URL no other route takes). Only a request whose handler sets the
locale is in it: a form, patch or stream route the page uses takes the field too. Every page in
an app with messages says its locale in `Content-Language` (RFC 9110, 8.5.4), so a client or a
cache can see which it got. Not chosen:
refusing to compile a `Public` page in an app with messages (whether its locale is in its URL
is known only when the handler runs, and a normalizing cache is a sound deploy), and a debug
warning on every such page (noise for that deploy)
([#784 A Public page in an app with messages varies on the raw Accept-Language header, so a CDN keeps one copy per browser's header string, or serves one language to everyone if it ignores Vary](https://github.com/corten-run/corten/issues/784)).

Stands on: platform (a shared cache keys a negotiated page on the raw `Accept-Language`:
CloudFront's guide warns of it, and Cloudflare keeps one copy per locale only under a rule);
reasoned (a locale in the URL is a key every cache already uses).

Revisit when: the CDNs the deploy guide names key a negotiated page on its locale by default, not
on the header's string.

Last checked: 2026-11-06, CloudFront's guide to the cache key and Cloudflare's Cache Rules, whose
Vary setting normalizes `Accept-Language` only when a rule turns it on, read at `62eb57f7`.
