# <a id="choice-upload-xhr"></a>**A write whose form hears its progress (`on:corten:progress`) is sent by `XMLHttpRequest`, in a module of its own; every other submit is a `fetch`.**

[Back to the design index](../design.md#choices)

`fetch` reports
nothing of a request body as it is sent, and `XMLHttpRequest`'s `upload` reports each step as
the browser's `ProgressEvent`. Only a same-origin `data-patch` form sent as
`multipart/form-data` with a progress handler goes this way, so other forms keep `fetch`'s
behavior, and `html!` refuses the handler on a form the runtime would never send so. The module
(`corten-upload`) is loaded by the pages with such a form; every page's runtime carries the few
lines that load it and hand it the form. Its answer is made a `Response` and read by the same
code as `fetch`'s, with the same abort (never sent once the signal is aborted) and the same
failure for a network error; a status a `Response` cannot have (above 599) is that failure
too, `corten:error` with status 0, where `fetch` would hand it on. Not chosen: a streamed request body (`ReadableStream` with
`duplex: "half"`), whose reads say what the browser took from the stream, not what was sent,
and which needs HTTP/2 or later in Chromium and is not sent by Firefox or WebKit; counting
bytes in a service worker, which sees the same stream.

Stands on: platform (`fetch` has no upload progress, and a streamed request body is not sent
by every engine; the HTTP/1.1 probe below does not test support over HTTP/2); reasoned
(one module only the pages that need it load keeps the cost off every other page; the
`Response` it hands back keeps one reading of an answer).

Revisit when: `fetch` reports a request body's progress in every engine the runtime supports
(the Fetch standard's `FetchObserver` or a successor); the module then goes, the submit is a
`fetch` again, and its redirects follow [Choice 15](015-corten-answer-headers.md).

Last checked: 2026-12-14, in Chromium 160, Firefox 162 and WebKit 27.2 (Playwright 1.66.0 on
Linux), `XMLHttpRequest.upload` reported all 65,536 bytes. No `FetchObserver` was exposed,
`fetch` read neither `observe` nor `onuploadprogress`, and a `ReadableStream` body with
`duplex: "half"` failed over HTTP/1.1;
2026-11-07, upload progress by `XMLHttpRequest`, probed in Chromium 156, Firefox
157 and WebKit 27.2 by the watchlist smoke test (`fetch` and streamed bodies read in the Fetch
standard and MDN, not probed).
