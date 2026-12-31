# <a id="choice-mcp-apps"></a>**An MCP tool's view is an MCP Apps UI resource: the endpoint serves `ui://` documents with `resources/list` and `resources/read` and names a tool's in `_meta.ui`, as the extension's 2026-01-26 revision specifies.**

[Back to the design index](../design.md#choices)

A view is an `agent::Ui` (the type named for the spec's `_meta.ui`), a name and a whole HTML
document given to `Tools::ui`, served at `ui://{endpoint}/{name}` as
`text/html;profile=mcp-app`. `Ui::shows(tool)` links a tool the agent and the view both call,
written in `tools/list` as `_meta.ui.resourceUri` alone (the spec's default visibility,
`["model", "app"]`), and `Ui::owns(tool)` one only the view calls, with `visibility: ["app"]`;
several tools may show one view, a tool shows one, and a view shows one at least.
`resources/list` names each view once, its `name` the URI's segment (MCP's identifier for
programs) and its `title`, for people, only when `Ui::title` gives one. `resources/read`
answers one content item whose `_meta.ui` carries what the view declares and nothing empty,
in the spec's own lists, one method each: `Ui::loads(origin)` for `resourceDomains`,
documented as allowing scripts too, since hosts apply that one list to scripts, stylesheets,
images, fonts and media alike; `Ui::connects` for `connectDomains`; `Ui::frames` for
`frameDomains`; `Ui::base` for `baseUriDomains`; `Ui::allow(Permission)` for `permissions`,
an `agent::Permission` of the spec's four (`Camera`, `Microphone`, `Geolocation`,
`ClipboardWrite`), so a permission the spec lacks does not build; and `Ui::border` for
`prefersBorder`. An origin is parsed as the endpoint's own are: `https` and a host, perhaps
with a non-zero port, `http` only on `localhost` or a loopback address, written lowercase
without its default port, and for `Ui::connects` `wss` too, and `ws` on loopback; a host whose
last label is a number (digits, or `0x` and hex digits) is an IPv4 address, read and written as
the WHATWG URL parser does (`127.1` is `127.0.0.1`), or refused where that parser fails
(`999.0.0.1`, `1.2.3.4.5`, `cards.123`), so no numeric host is written that `new URL` throws on
or that names another host than the browser reads; anything else panics at startup naming the
method and the value. That refuses the spec's wildcard
subdomains (`https://*.example.com`): a wildcard in `resourceDomains` lets every subdomain run
scripts in the view, one serving users' uploads included, so each origin is named. The one
field left unwritten is `domain`, the view's own sandbox origin, whose format each host
defines and a server must read from that host's documents; it waits for an app that targets
one host. The answers to both methods are written once when the route is made and sent as
written, and go through the path `tools/list` does: an endpoint whose tools take a `Caller`
finds it first and answers that caller alone ([Choice 93](093-tool-caller.md)). Only an
endpoint with a view adds `resources` and `extensions["io.modelcontextprotocol/ui"]` to
`initialize`'s capabilities, for every revision it agrees, and answers `resources/*` (an empty
`resources/templates/list` too, since its views are fixed URIs); one without answers every
method as before, `-32601` for those included. A read of a URI it does not serve, matched
exactly, is `-32002` with the URI in `data`, as 2025-11-25 says, one without a URI `-32602`.
A view that shows no tool, one the endpoint lacks or one twice, two views at one URI, a tool
two views show, a view name that is not one lowercase path segment (no `%` and no capitals,
so the URI a host reads is the one written) and an endpoint name that cannot be a lowercase
URI authority (a host may lowercase it) each panic at startup, naming them, so no link
dangles. The extension is the standard ([Rule 10](../design.md#rule-standard-formats)): Corten adds no
format of its own, and a host that does not render views still gets the call's text and
`structuredContent`, unchanged. The endpoint departs from one of the spec's SHOULDs: servers
should check a client's capabilities before listing tools with views, and this endpoint lists
the same tools, `_meta.ui` included, and the same views to every client, since it keeps no
session, so `tools/list` cannot know what an earlier `initialize` said.
Not chosen: mcp-ui's pre-standard embedded resources (a `ui://` resource with the HTML in every
tool result), which the extension replaced with templates a host can review and cache before a
call, and whose packages now implement it; OpenAI's Apps SDK (`window.openai` and its
`openai/` `_meta` keys), one host's API, which that host now reads MCP Apps beside; the flat
`_meta["ui/resourceUri"]` key, which the spec deprecates and drops before general availability;
a session to keep each client's capabilities for that SHOULD, which the endpoint does not have
for anything else; taking the `security::Sources` a part of the app's pages is declared with,
which has a list per directive where the spec has one `resourceDomains` for scripts and the
rest alike, so an origin given as `img_src` would have let the view run scripts from it without
a word, and a page's keywords and schemes (`'self'`, `data:`) would have needed refusing one by
one; taking `security::Feature` for permissions, which names a dozen features the spec cannot
ask for and not `clipboardWrite`; and linking a tool to its view at compile time, when tools
are named by strings the endpoint already checks at startup ([Rule 8](../design.md#rule-compile-errors)).

`Ui::view` writes the document from an `html!` document, an explicit list of components and
the app's public origin (parsed and written as the origins above are) when the app starts
([#3519 Render an html! view as a self-contained MCP App document that works under the host's sandbox and declared CSP](https://github.com/corten-run/corten/issues/3519)):
one inline `<style>` (the components' stylesheets, `tokens!` files among them, and the values
the render wrote), one inline `<script type="module">` (the view runtime `embed.js`, which is
the handlers runtime with `corten/host`, then `corten/views` when a script imports it, then
each script the render used as a function registered by name), and a
`<meta http-equiv="Content-Security-Policy">` that allows the two by their sha256 hashes
(of the text with its line ends as `\n`, as the HTML parser reads it before hashing), images
and fonts as `data:` only, `base-uri 'none'`, `form-action 'none'` and Trusted Types. It loads
nothing, so it declares no `_meta.ui.csp`, `Ui::loads`, `connects`, `frames` and `base` panic
on it, and it holds under the sandbox's policy (the spec's default when nothing is declared)
and its own together. What it cannot hold panics at startup, naming the view: live parts, parts
to read again and the whole runtime's other marks (`WHOLE_ONLY` in `js/marks.js`), and
`data-patch` forms (they need the app's server), script forms a function body cannot be
(imports other than by name from `corten`, `corten/host` and `corten/views`, exports other than
functions, `import.meta`, dynamic imports), the format, field, upload, part, events and keys
modules by name, a `style` attribute, a stylesheet's `@import`, inline text with `</script`,
`<!--`, `</style` or a NUL, and anything in its markup or stylesheet that would make a request
its policy blocks, with one exception: a form's address (`action`, `formaction`), whose post
the policy refuses as it is sent. A link's `ping` and an `attributionsrc`, which make requests
of their own, are refused whatever they hold. The policy allows `data:` only for `img-src` and
`font-src`, so a `data:` URL is held only where the fetch is an image or a font: the `src` of
an `<img>`, an `<input>` or a `<mglyph>`, a `poster`, each candidate of a `srcset`, the
obsolete `background` on any element, the `href` of SVG's `image` and `feImage`, a CSS image
(`background-image`, `content`, `cursor`, `list-style-image`, `border-image`, a mask without a
`#`) and an `@font-face` rule's `src`. A reference to the document's own element (`#id`) is
held only where it names an element rather than fetches: an `href` on any element but `<a>` and
`<area>` (whose addresses are where the user goes, not loads) and SVG's `image` and `feImage`
(which fetch it as an image), as on `<use>` or a gradient, and the `url(..)` of a paint server,
filter, clip path, marker or mask (`fill`, `stroke`, `filter`, `clip-path`, `marker-start`,
`mask`) in a stylesheet or a presentation attribute. Everything else is refused: any URL in the
`src` of a `<video>`, an `<audio>`, a `<source>` or a `<track>` and in `html!`'s other URL
attributes, a `data:` URL that names a document (a paint server's, a `<use>`'s), a URL in a
custom property or another property (where what it loads is not known), an image a `var()`
gives, and an SVG animation (`set`, `animate` and the rest) that sets an attribute that loads,
or sets a presentation attribute to a URL its property refuses. A stylesheet is read as CSS
Syntax tokens, with the tokenizer the components' stylesheets are compiled with, each URL (of a
`url(..)`, a `src(..)`, an `image(..)` or an `image-set(..)`) by the declaration it is in.
Markup is read as the HTML tokenizer reads it, and where that depends on whether an element is
HTML's or SVG's (a `<title>`'s or `<textarea>`'s content, a `<![CDATA[`), which the check does
not follow, it is read both ways and refused if either reading loads. A quoted value in a tag
one reading reads can hold the tags another reads (`<textarea><a title='</textarea>`), which
read again from each would take time in the square of the length, so the check reads at most
16 times the markup's length and refuses markup that would need more (its error names `&lt;`
and `&gt;` for such values); in what it checks, a named character reference other than the
five Corten writes is refused rather than read, since the parser knows some two thousand.
Each errs toward refusing markup that would load nothing over starting a view whose loads its
policy blocks. A `<meta http-equiv="refresh">` (its `http-equiv` in any case, its references
read) is refused as `<base>` is: it is navigation, which the policy does not govern, and would
send the host's frame anywhere, and a view, whose links open through the host, never needs it.
A top-level `await` in a script is not refused, since Corten does not parse scripts,
and stops every script of the document: a documented limit. A script that talks to the host
imports `corten/host`
([#3520 A view in an MCP Apps host has no typed bridge to its tool's input, result and other tools](https://github.com/corten-run/corten/issues/3520)):
`shown` and `context` take a `signal` and return nothing, `call` and `openLink` return
promises, a link's click (an `<a href>`'s, an `<area href>`'s, or SVG's `<a>`'s by its `href` or
`xlink:href`, in an open shadow tree too; but a `#fragment`'s, which scrolls
in script using HTML's potential indicated-element lookup since a view loaded by
`srcdoc` would leave its document for one) becomes `ui/open-link` read against the app's
origin, and a submit is cancelled but a `method="dialog"` one; each tool's input and output reach scripts as the `Tools` interface `corten::types`
writes. On a page the module is served like `corten/keys` and does nothing, since only the
embed build talks to a host: a page another site frames posts nothing to its parent.
Not chosen either: a document that loads the app's assets from its origin (`resourceDomains`
naming the app), which needs the app reachable from the host's network and a list each host
must approve, and hands the view's scripts to a second copy of the page's runtime; the
official `App` class of `@modelcontextprotocol/ext-apps` in the view, whose build with its
dependencies (`app-with-deps.js`, 2.2.0) is 264,627 bytes, 70,591 gzipped, about twelve times
the view's whole runtime gzipped; and the host's own `ui/message`,
`ui/update-model-context` and display modes, which wait for an app that needs them.

Stands on: platform (MCP Apps 2026-01-26, `specification/2026-01-26/apps.mdx`, status Stable:
`_meta.ui.resourceUri` and `visibility`, `text/html;profile=mcp-app`, `resources/read`'s
`_meta.ui` with `csp` (one `resourceDomains` for scripts, styles, images, fonts and media,
wildcard subdomains allowed, and `connectDomains`, `frameDomains` and `baseUriDomains`),
`permissions` (`camera`, `microphone`, `geolocation`, `clipboardWrite`), `domain`, whose
format is host-dependent, and `prefersBorder`, the extension's identifier, the rule that a host
renders a view when "`ui.resourceUri` is present and host supports MCP Apps", which no server
declaration gates, and Server Behavior's "Servers SHOULD check client capabilities"; MCP
2025-11-25 Resources: the `resources` capability, `name` and `title`, `resources/list`,
`resources/read`, `resources/templates/list` and `-32002` for a resource not found, which MCP
2026-07-28 makes `-32602`; the `ServerCapabilities` of MCP 2025-11-25, 2025-06-18 and
2025-03-26, which "is not a closed set:
any server can define its own, additional capabilities", so the `extensions` key that MCP
2026-07-28 and the draft define is allowed in the revisions the endpoint speaks, and
2025-11-25's Lifecycle's "Only use capabilities that were successfully negotiated", which
`resources` meets; the WHATWG URL Standard's host parser, for an IPv4 address and a host whose
last label is a number; the HTML tokenizer's RCDATA, RAWTEXT and CDATA states, which the
markup scan follows; and CSP Level 3's `img-src` for SVG `<image>`, `<feImage>` and a `mask`
without `#`, and `form-action` in a policy a `<meta>` delivers); measured (`tests::cache::what_an_mcp_call_costs` under callgrind with jemalloc
preloaded, a release build with `--features agent`, 1,200 calls less 200 over 1,000, two runs
of each case at `7339283315` and at `d0c7cda9e3`, which agreed within 0.1 instructions, the
first shown: a call to an endpoint for anyone is 23,719.8 instructions and 51 allocations
against 23,724.9 and 51 before, and to one whose tool takes the caller 26,909.7 and 57 against
26,916.6 and 57, so a tool call pays nothing measurable for views; the endpoint in that test
has none, and a call to one with a view, or a read, was not counted; `46a8cf52c9` and
`04f5ef19fa` change only how views are checked and written at startup, not the path a call
takes, so they were not counted again; card-market's item view document as `resources/read`
returns it at `13b361d295` is 26,351 bytes, 10,021 gzipped, and
`examples/card-market/smoke.mjs` draws it in a host made with
`@modelcontextprotocol/ext-apps` 2.2.0's `AppBridge`, behind a sandbox proxy on a second
origin under the spec's default policy, in Chromium, Firefox and WebKit: the handshake, the
tool's input and result, a failed result and a failed call, a second tool called, a cancelled
and an aborted call, a context changed later, the host's ping and teardown, the frame's height,
the view drawn in standards mode (`compatMode`), links (an `<a>`'s, an `<area>`'s and an
SVG `<a>`'s by `href` and by `xlink:href`, and one in a shadow tree) and `openLink` through the host, a
fragment link scrolled to and focusing its target in script, with the view written by the proxy
and with it loaded by `srcdoc` (the frame keeping its document), a form's and a dialog's submit,
no policy violation, and `corten/host` inert on an ordinary framed page); reasoned (each answer is written once and its links
checked against the tools when the route is made, so a read costs a map lookup and a tool
call takes the path it took; resources go through the path `tools/list` takes, which
[Choice 93](093-tool-caller.md) identifies and keeps private); bet (a 2025-11-25, 2025-06-18
or 2025-03-26 client tolerates a capability it does not know, the `extensions` entry, and a
client that does not render MCP Apps is unharmed by `_meta.ui` on a tool and `ui://`
documents in `resources/list` it never negotiated, ignoring the one and listing or skipping
the other); value (standards first, Value 2, and one server for every surface, Value 8: the
tool's result and its view come from one handler).

Revisit when: a later dated MCP Apps revision is Stable; the spec adds `externalUrl` (a view
that is a remote page, so a Corten page could be the view as it is, and the inlined document
is no longer the only way); hosts keep a view's state across reloads (`ui/set-view-state`,
which `@modelcontextprotocol/ext-apps` 2.2.0 already has), so a view could hold more than
`keep` gives it; Corten speaks MCP
2026-07-28 (`agent::PROTOCOL_VERSIONS`), where the server's `extensions` capability is defined
and a resource not found is `-32602`, not `-32002` (its clients should still accept `-32002`),
so the code moves with the revision a request names; a client fails or misrenders on
`_meta.ui` or `ui://` resources it did not negotiate, or the endpoint gains a session, either
of which brings the SHOULD back; an app needs `domain` or a wildcard origin; or a host an app
targets renders a view only from the flat key or a host-specific `_meta`.

Last checked: 2026-12-20, `specification/2026-01-26/apps.mdx` as
`modelcontextprotocol/ext-apps@298e884ec3` wrote it, unchanged since; 2026-12-20, the
2025-11-25 and 2026-07-28 Resources pages, the 2025-11-25 Lifecycle page and the 2025-03-26,
2025-06-18, 2025-11-25, 2026-07-28 and draft schemas at
`modelcontextprotocol/modelcontextprotocol@4f01812225`;
2026-12-20, the callgrind counts above at `7339283315` and `d0c7cda9e3`; 2026-12-20, the
tests and doctests in `crates/corten/src/agent.rs` and the MCP cache tests at `04f5ef19fa`; 2026-12-20, the view's document and
`corten/host` at `13b361d295` against `@modelcontextprotocol/ext-apps` 2.2.0 (`AppBridge`, the
spec's sandbox proxy as its basic host writes it, and that proxy loading the view by `srcdoc`)
in `examples/card-market/smoke.mjs`, in Chromium, Firefox and WebKit; 2026-12-21, in review
at `1d73cf122d`, the origin rule ported to JavaScript against Node's WHATWG `URL` on 277,499
random hosts of digits, `a` to `g`, `x` and dots, with no disagreement, and the markup scan
traced against the HTML tokenizer's states and CSS Syntax, with no input found that loads past
it (the CSP premises were reasoned from the specification, not run in a browser for this change);
2026-12-21, at `93028ea7e0`, the `<area>`, SVG and shadow-tree links in `examples/card-market/smoke.mjs`, in
Chromium, Firefox and WebKit.
