// The requests the kit sends, the answer each must get, and how a connection's bytes are split
// into answers. Placement copies and hashes this one file, so it has no local imports.
import zlib from "node:zlib";

export const CONTINUE = "HTTP/1.1 100 Continue\r\n\r\n";
export const OFFER_REPLIES = 16;
const DISCARD_CAP = 24 * 1024;

/** @param {number} port @param {boolean} atCap */
export function abandonedUpload(port, atCap) {
  const head = Buffer.from(`POST /discard HTTP/1.1\r\nHost: localhost:${port}\r\nContent-Length: 32768\r\nExpect: 100-continue\r\n\r\n`);
  const first = Buffer.from("x");
  const tail = Buffer.alloc(DISCARD_CAP - Number(!atCap), 0x79);
  return { head, first, tail };
}

/** @param {number} port */
export function resetUpload(port) {
  const head = Buffer.from(`POST /baseline11?a=1&b=2 HTTP/1.1\r\nHost: localhost:${port}\r\nContent-Type: text/plain\r\nContent-Length: 400\r\nExpect: 100-continue\r\n\r\n`);
  return { head, first: Buffer.from(" ") };
}

/** Queue more than the initial read brings in, but less than the bounded closing drain.
 * @param {number} port */
export function closingPipeline(port) {
  const head = `GET /socket HTTP/1.1\r\nHost: localhost:${port}\r\nConnection: close\r\n\r\n`;
  const tail = `GET /socket HTTP/1.1\r\nHost: localhost:${port}\r\n\r\n`.repeat(128);
  return { head, tail };
}

/** @param {number} port */
function offerRequests(port) {
  return Buffer.from(Array.from({ length: OFFER_REPLIES }, (_, i) =>
    `GET /unstaged11?a=${i + 1} HTTP/1.1\r\nHost: localhost:${port}\r\n\r\n`).join(""));
}

/** Two fields a traced service client adds (W3C Trace Context and a request id). */
const FIELDS = ["X-Request-Id: 4bf92f3577b34da6", "Traceparent: 00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01"];

/** The header lines a browser sends with a navigation (Firefox 140's). */
const BROWSER = [
  "User-Agent: Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0",
  "Accept: text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
  "Accept-Language: en-US,en;q=0.5",
  "Accept-Encoding: gzip, deflate, br, zstd",
  "Sec-Fetch-Dest: document",
  "Sec-Fetch-Mode: navigate",
  "Sec-Fetch-Site: none",
];

// The strong identity tag for the probe's fixed bytes, not a process-keyed page tag.
export const FILE_TAG = '"0f7aa279888e1555"';
// The `Strict-Transport-Security` an app whose policy says `hsts` sends: one year, subdomains.
export const HSTS = "max-age=31536000; includeSubDomains";
// Match the probe's numbered ASCII blocks: the range must identify one offset in the file.
const FILE_BODY = Array.from({ length: 3520 }, (_, i) => {
  const at = i % 89;
  return String.fromCharCode(at === 0 ? 126 : at === 1 ? 33 + Math.floor(i / 89) : 33 + at);
}).join("");
const FILE_URL = "/assets/000000000000/track.vtt";
const FILE_RANGE = "Range: bytes=157-1180";
const FILE_PART = FILE_BODY.slice(157, 1181);

const get = (path, more = [], version = "1.1") => (port) => Buffer.from([`GET ${path} HTTP/${version}`, `Host: localhost:${port}`, ...more, "", ""].join("\r\n"), "latin1");

// Captured on localhost from Firefox 159, with only the authority replaced. The identity
// variant changes the encoding offer to model a proxy forwarding the read without compression.
// `more` follows the captured lines.
const firefoxRead = (accept, encoding, priority, more = []) => (port) => get("/read/7", [
  "User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:159.0) Gecko/20100101 Firefox/159.0",
  `Accept: ${accept}`,
  "Accept-Language: en-US",
  `Accept-Encoding: ${encoding}`,
  `Referer: http://localhost:${port}/`,
  "Connection: keep-alive",
  "Sec-Fetch-Dest: empty",
  "Sec-Fetch-Mode: cors",
  "Sec-Fetch-Site: same-origin",
  `Priority: ${priority}`,
  ...more,
])(port);
// Node 24.22.1 `fetch`'s fields; `more` follows them.
const nodeRead = (more = []) => get("/read/7", [
  "Connection: keep-alive", "Accept: */*", "Accept-Language: *", "Sec-Fetch-Mode: cors", "User-Agent: node",
  "Accept-Encoding: gzip, deflate", ...more,
]);
/** A GET with `Host` after the browser's lines: the last of eight. */
const last = (path) => (port) => Buffer.from([`GET ${path} HTTP/1.1`, ...BROWSER, `Host: localhost:${port}`, "", ""].join("\r\n"), "latin1");
/** A GET whose `Host` is `name` and the port. */
const hosted = (path, name) => (port) => Buffer.from([`GET ${path} HTTP/1.1`, `Host: ${name}:${port}`, "", ""].join("\r\n"), "latin1");
/** A JSON write to the `json-read` API, `Params` and a `Json<u32>` body in and `Json<u32>` out,
 * with `fields` after `Host` and `after` after its type and length.
 * @param {(port: number) => string[]} fields @param {(port: number) => string[]} [after] */
const jsonWrite = (fields, after = () => []) => (/** @type {number} */ port) => Buffer.from([
  "POST /read/sum/7 HTTP/1.1", `Host: localhost:${port}`, ...fields(port), "Content-Type: application/json", "Content-Length: 2",
  ...after(port), "", "20",
].join("\r\n"), "latin1");
const post = (path, type, body, absolute = false, more = /** @type {string[]} */ ([]), after = /** @type {string[]} */ ([])) => (port) => {
  const origin = `http://localhost:${port}`;
  return Buffer.from([`POST ${absolute ? origin + path : path} HTTP/1.1`, `Host: localhost:${port}`, ...more, ...(absolute ? [`Origin: ${origin}`] : []), `Content-Type: ${type}`, `Content-Length: ${body.length}`, ...after, "", body].join("\r\n"), "latin1");
};

/**
 * A JSON document read whole as a `serde_json::Value`, as an app that takes JSON of no fixed
 * shape reads it: an array of 17 records with nested objects and arrays, integers, fractions,
 * strings with escapes (a quote, a backslash, a tab and a control character written `\u0007`) and
 * text beyond ASCII, booleans and null, 7,295 bytes of UTF-8 and eight levels deep, as the
 * HttpArena `json` profile's documents are. With its head it fits one of the connection's 8,192-byte
 * reads, so every request's body is settled the same way and the count is the `Value` read, not
 * the connection taking the body in two reads by turns. `VALUE_WIRE` is its UTF-8 bytes as the
 * Latin-1 string the requests are built from.
 */
export const VALUE_RECORDS = 17;
export const VALUE_DOCUMENT = JSON.stringify(Array.from({ length: VALUE_RECORDS }, (_, i) => ({
  id: 100000000 + i * 7919,
  name: `Record ${i} of the value case`,
  label: i % 2 ? "Café crème, naïve façade" : "東京の天気 · Größe ±5 °C",
  active: i % 3 !== 0,
  score: i + 0.25,
  tags: ["alpha", `beta-${i}`, "gamma"],
  owner: { id: 4000 + i, handle: `owner_${i}`, verified: i % 2 === 0, note: null },
  history: [{ at: 1700000000 + i, change: -1.5 }, { at: 1700003600 + i, change: 2.75 }],
  text: 'A "quoted" word, a back\\slash, a tab\tand a bell\u0007 here',
  nested: { level: { deeper: { deepest: [i, [i + 1, [i + 2]]] } } },
})));
export const VALUE_WIRE = Buffer.from(VALUE_DOCUMENT, "utf8").latin1Slice();

/** Frame a body whose validated positive chunk sizes add up to its byte length.
 * @param {Buffer} body @param {number[]} sizes @param {boolean} [extensions] */
export function chunkedBody(body, sizes, extensions = false) {
  const suffix = extensions ? " \t;probe=sample" : "";
  const wire = Buffer.alloc(body.length + sizes.reduce((total, size) => total + size.toString(16).length + suffix.length + 4, 5 + suffix.length));
  let at = 0, from = 0;
  for (const size of sizes) {
    at += wire.write(`${size.toString(16)}${suffix}\r\n`, at, "ascii");
    at += body.copy(wire, at, from, from + size);
    at += wire.write("\r\n", at, "ascii");
    from += size;
  }
  wire.write(`0${suffix}\r\n\r\n`, at, "ascii");
  return wire;
}

// This counts per-chunk handling: 18 size lines and their line ends, with one nonzero digit
// per chunk so losing any chunk changes the parsed value. Bulk bytes belong in a placement workload.
const digits = Buffer.from("123456789123456789");
const chunks = Array(digits.length).fill(1);
const postChunks = (/** @type {Buffer} */ wire) => (/** @type {number} */ port) => Buffer.concat([
  Buffer.from(`POST /baseline11?a=1&b=2 HTTP/1.1\r\nHost: localhost:${port}\r\nContent-Type: text/plain\r\nTransfer-Encoding: chunked\r\n\r\n`),
  wire,
]);

/**
 * A name of 40 bytes, as a site's host on a CDN is, one of 4,096 that ends in `_`, one of
 * 4,096 that ends in a percent-encoded byte, and one of 6, shorter than the eight bytes a name
 * must have to be read in line; and a name under `localhost`, which an app with Corten's
 * default names answers to, whose 11 bytes before `.localhost` are read in line.
 */
const NAME = "shop-2.example-cdn.region-9.example.test";
const LONG = `${"a".repeat(4095)}_`;
const ENCODED = `${"a".repeat(4093)}%4a`;
const SHORT = "a.test";
const SUBDOMAIN = "seller-desk.localhost";
const POST_BODY = " ".repeat(398) + "20";

/** The separate HTTP head and body of the kit's fixed-width post-body fixture. @param {Buffer} request */
export function postReadBounds(request) {
  const head = request.indexOf("\r\n\r\n") + 4;
  if (head < 4 || head + POST_BODY.length >= request.length) throw new Error("not a complete post-body fixture");
  return { head, bodyEnd: head + POST_BODY.length, end: request.length };
}

/** The second head's suffix starts past the limit after a leading empty line and a method.
 * @param {(port: number) => string} tail */
const postThenLong = (tail) => (/** @type {number} */ port) => Buffer.concat([
  post("/baseline11?a=1&b=2", "text/plain", POST_BODY)(port),
  Buffer.from(`\r\n${"A".repeat(298)}${tail(port)}`),
]);

/** The probe's page: from its doctype to its last row, 119 and 7 times 119. */
const PAGE = /^<!DOCTYPE html>.*<td>119<\/td><td>A row of the page, about as long as a row of a listing is<\/td><td>833<\/td><\/tr><\/table><\/main><\/body><\/html>$/s;

// Same URL, without Accept. Used only before recording the screen's answer, never counted.
export const screenDocument = get("/listing");
const LISTING = /^<!DOCTYPE html><html\b[^>]*><head>.*<title>Listing<\/title>.*<\/head><body><main>Ashen<\/main><\/body><\/html>$/s;
const ERROR_PAGE = /^<!DOCTYPE html><html lang="[a-zA-Z0-9-]+"><head><meta charset="utf-8"><title>Error<\/title>.*<\/head><body><main><p>error<\/p><\/main><\/body><\/html>$/s;

// This probe renders a literal body/main/label. Only complete double-quoted attributes
// may vary in its generated head tags; the two setup scripts contain no literal '<'.
const PREFILL_START = /^<!DOCTYPE html><html lang="[a-zA-Z0-9-]+"><head><meta charset="utf-8"><title>Number field prefill<\/title>/;
const GENERATED_HEAD = /(?:(?:<meta|<link)(?: [a-z][a-z0-9-]*="[^"<>]*")+>|<script(?: [a-z][a-z0-9-]*="[^"<>]*")*>[^<]*<\/script>)*<\/head><body><main>/;
const PREFILL_END = /<\/label><\/main><\/body><\/html>$/;
export const prefill = (/** @type {RegExp} */ input) => new RegExp(PREFILL_START.source + GENERATED_HEAD.source + "<label>Amount" + input.source + PREFILL_END.source);

// The same four descriptions in both answers. Only the last needs escaping.
const descriptions = [
  "The oak writing desk has two shallow drawers and a shelf under the top for notebooks. " +
    "There is a pale ring near the back left corner where a plant stood, but the rest of the finish is even.",
  "This brass reading lamp clips to the edge of a shelf or a desk. The arm holds its position " +
    "at any angle and the felt pads on the clamp are new. A spare warm white bulb comes with it.",
  "The set of three linen storage boxes fits on a narrow bookcase. Each lid lifts off and the " +
    "boxes nest inside one another for transport. The largest has a small ink mark on the lining.",
  "I used this folding chair at a sewing table for several years. The hinges move freely and " +
    'the seat still has its original blue canvas. The paper label underneath reads "Hale & Sons".',
];
export const PROSE_MAIN = "<h1>Items</h1>" + descriptions.map(text =>
  `<p>${text.replaceAll("&", "&amp;").replaceAll('"', "&quot;")}</p>`).join("");
const PROSE_START = /^<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>Items<\/title>/;
const PROSE_END = PROSE_MAIN.replace(/[.*+?^${}()|[\]\\]/g, "\\$&") + "</main></body></html>$";
const PROSE_PAGE = new RegExp(PROSE_START.source + GENERATED_HEAD.source + PROSE_END);
/** The same items under a layout that names whom its read found and draws the count it gave them. */
const LAYOUT_PAGE = new RegExp('^<!DOCTYPE html>.*<meta name="corten-callers" content="[0-9a-f]{16}">.*<header>Count 7</header><main>' + PROSE_END, "s");

/**
 * Each case: the probe's configuration that answers it, its request for a port, and the answer
 * it must get: the body (as Latin-1 text, the whole of it or what it matches) and the
 * `Content-Encoding`, none unless given. A body sent with an encoding is the case's once decoded.
 * `status` overrides the ordinary 200; `allow` is the method list on the bodyless 204.
 * `cache`, `setCookie`, `cookies` (`corten-cookies`) and `location` require the exact UTF-8 bytes of one field value.
 * `hosts` is the `HOSTS` the probe is started with (`*`: it answers to any host); without it
 * the probe answers to its own, `localhost` and IP addresses. `own` starts the probe with
 * `App::own_http1(true)` (`PROBE_OWN_HTTP1=1`); otherwise the probe selects hyper.
 * `before` names a request sent once and checked on the same connection before the case's requests.
 * `turnover` opens a connection per request. `reset` reads the answer then resets the socket;
 * `bodyReset` resets during the upload; the remaining cases read through server EOF.
 * `quiet` sends a FIN immediately after the request and expects the quiet bound's 503 at that HTTP version.
 * `replyAfterFin` sends the same FIN but requires a successful reply and a syscall witness in the count.
 * `discardUpload` checks the quiet 503 at the upload cap without sending FIN.
 * `closingDrain` sends a closing request and a queued pipeline, then FIN; only the first reply is expected.
 * `bodyReset` resets an incomplete upload after reading 100 Continue.
 * `stalledOffer` sends a batch and FIN, then expects the ordered replies from the one offer.
 * `afterPost` requires the kept `post` answer before the closing answer, on each connection.
 * `parkedFin` holds FIN after a standalone refusal until the server enters its reactor turn.
 * `keep10` sends one request at a time on a kept HTTP/1.0 connection and requires that mode in the answer.
 * `wideCache` counts it with a larger thread cache in the allocator, which steadies its count (README.md, The allocator).
 * `accessLog` enables `App::access_log` and the probe's access event sink (`PROBE_ACCESS_LOG=1`).
 * `hsts` requires one `Strict-Transport-Security` with that value, as an app whose policy says `hsts`
 * (`api-hsts`) sends it; `null` requires none.
 * @typedef {{ configuration: "static" | "static-pass" | "api" | "api-hsts" | "planned-text" | "pages" | "public-page" | "caller-page" | "new-pages" | "cost-patch" | "cost-layout" | "relay" | "error-pages" | "screen" | "switch" | "answers" | "prose" | "json-read" | "json-value" | "response-fields" | "rebuilt" | "prefills" | "short-head" | "unsendable-head" | "quiet" | "fin-reply" | "idle-feed" | "discard" | "stalled-offer" | "planned-json" | "words-api" | "words-cors" | "words-write" | "words-pages" | "server-tower" | "server-router" | "server-app" | "server-alone" | "server-floor" | "api-layer" | "api-middleware" | "tunnel", hosts?: "*", own?: true, accessLog?: true, before?: "post", split?: true, keep10?: true, turnover?: "close" | "switch" | "tunnel" | "no-answer" | "reset", quiet?: "1.0" | "1.1", replyAfterFin?: true, discardUpload?: true, closingDrain?: true, bodyReset?: true, stalledOffer?: true, afterPost?: true, parkedFin?: true, wideCache?: true, eachNew?: true, request: (port: number) => Buffer, body: string | RegExp, encoding?: "zstd" | "br" | "gzip", type?: string, status?: 206 | 304 | 412 | 416 | 204 | 301 | 400 | 403 | 431 | 500 | 501 | 503, cache?: string, allow?: string, setCookie?: string, cookies?: string, location?: string, hsts?: string | null }} Case
 */
/** @type {Pick<Case, "configuration" | "type" | "body">} */
const jsonRead = { configuration: "json-read", type: "application/json", body: "7" };
const jsonWritten = { configuration: "json-read", type: "application/json", body: "27" };
const browserEncoding = "gzip, deflate, br, zstd";

/** @type {Record<string, Case>} */
const off = {
  // A route in an API: typed query parameters in, a short String out. The GET takes the stages,
  // and the POST, which reads its body as a String, the planned write on a native connection.
  get: { configuration: "api", request: get("/baseline11?a=1&b=2"), body: "3" },
  post: { configuration: "api", request: post("/baseline11?a=1&b=2", "text/plain", "20"), body: "23" },
  "post-absolute": { configuration: "api", request: post("/baseline11?a=1&b=2", "text/plain", "20", true), body: "23" },
  // The same GET from a route that says `unstaged`, and the shortest unstaged answer.
  unstaged: { configuration: "api", request: get("/unstaged11?a=1&b=2"), body: "3" },
  pipeline: { configuration: "api", request: get("/pipeline"), body: "ok" },
  // In an app without an API: a short text answer and a page.
  text: { configuration: "pages", request: get("/text"), body: "ok" },
  page: { configuration: "pages", request: get("/page"), body: PAGE },
  "page-prose": { configuration: "prose", request: get("/prose"), type: "text/html; charset=utf-8", body: PROSE_PAGE },
  "page-public": { configuration: "public-page", request: get("/page"), body: PAGE },
  "error-page": { configuration: "error-pages", request: get("/failure"), status: 500, type: "text/html; charset=utf-8", cache: "private, no-cache", body: ERROR_PAGE },
  "error-page-private": { configuration: "error-pages", request: get("/private-failure"), status: 500, type: "text/html; charset=utf-8", cache: "private, no-cache", body: ERROR_PAGE },
  "error-page-relayed": { configuration: "error-pages", request: get("/relayed-failure"), status: 500, type: "text/html; charset=utf-8", cache: "private, no-cache", body: ERROR_PAGE },
  "prefill-f32": {
    configuration: "prefills", request: get("/prefill-f32"), type: "text/html; charset=utf-8",
    body: prefill(/<input type="number" name="gauge" value="335545\.10" min="0" max="1000000" step="0\.05">/),
  },
  "prefill-f32-exact": {
    configuration: "prefills", request: get("/prefill-f32-exact"), type: "text/html; charset=utf-8",
    body: prefill(/<input type="number" name="gauge" value="335545\.25" min="0" max="1000000" step="0\.05">/),
  },
  "prefill-f64": {
    configuration: "prefills", request: get("/prefill-f64"), type: "text/html; charset=utf-8",
    body: prefill(/<input type="number" name="amount" value="0\.35" min="0\.35" max="10" step="1">/),
  },
  // The same with a browser's header lines: the page is compressed, the short answers are not.
  "get-browser": { configuration: "api", request: get("/baseline11?a=1&b=2", BROWSER), body: "3" },
  "text-browser": { configuration: "pages", request: get("/text", BROWSER), body: "ok" },
  "page-browser": { configuration: "pages", request: get("/page", BROWSER), body: PAGE, encoding: "zstd" },
  // A page no request had before: `page-browser` sends one page again and again.
  "page-new-browser": { configuration: "new-pages", eachNew: true, request: get("/page", BROWSER), body: PAGE, encoding: "zstd" },
  // The same page to a browser that is signed in, whose handler reads the caller, and to one that
  // has it: `*` matches whatever tag the page has, which is keyed to the process.
  "page-caller-browser": { configuration: "caller-page", request: get("/page", [...BROWSER, "Cookie: session=1"]), body: PAGE, encoding: "zstd" },
  "page-304-browser": { configuration: "pages", request: get("/page", [...BROWSER, "If-None-Match: *"]), status: 304, body: "" },
  // The signed-in page with a `Set-Cookie`, to a client that offers no coding: compression would
  // hide what the head costs.
  "page-caller-cookie": {
    configuration: "caller-page", request: get("/page/cookie", ["Cookie: session=1"]), body: PAGE,
    setCookie: "session=1; Path=/; SameSite=Lax; HttpOnly; Secure",
  },
  "patch-cookie": {
    configuration: "cost-patch", request: post("/patch", "text/plain", "", false, ["Cookie: theme=dark", "Corten: action"]),
    body: /^<p id="[^"]+">saved<\/p>$/,
    setCookie: "session=1; Path=/; SameSite=Lax; HttpOnly; Secure", cookies: "changed",
  },
  "page-layout": { configuration: "cost-layout", request: get("/page", ["Cookie: session=1"]), body: LAYOUT_PAGE },
  // `get` and `unstaged` to an app that answers to any host, which reads a `Host` by itself and
  // not against names: with `Host` first, and last of a browser's eight lines.
  "get-any": { configuration: "api", hosts: "*", request: get("/baseline11?a=1&b=2"), body: "3" },
  "unstaged-any": { configuration: "api", hosts: "*", request: get("/unstaged11?a=1&b=2"), body: "3" },
  "get-any-last": { configuration: "api", hosts: "*", request: last("/baseline11?a=1&b=2"), body: "3" },
  "unstaged-any-last": { configuration: "api", hosts: "*", request: last("/unstaged11?a=1&b=2"), body: "3" },
  // `unstaged-any` with a longer name than `localhost`: one of 40 bytes of letters, digits, `-`
  // and `.`, and one of 4,095 `a` and a `_`, which a name holds but is none of those, last.
  "unstaged-any-name": { configuration: "api", hosts: "*", request: hosted("/unstaged11?a=1&b=2", NAME), body: "3" },
  "unstaged-any-long": { configuration: "api", hosts: "*", request: hosted("/unstaged11?a=1&b=2", LONG), body: "3" },
  // 4,093 `a` and `%4a`: the percent-encoded byte is read from the look that found the `%`, the
  // last 16 bytes, and a reader that read it from the name's start would read 4,080 bytes more.
  // This counts that read; a unit test in `security.rs`, not this case, catches the longer one.
  "unstaged-any-encoded": { configuration: "api", hosts: "*", request: hosted("/unstaged11?a=1&b=2", ENCODED), body: "3" },
  // `unstaged-any` with a name shorter than `localhost` and than the eight bytes read in line:
  // `a.test`, read by the table out of line.
  "unstaged-any-short": { configuration: "api", hosts: "*", request: hosted("/unstaged11?a=1&b=2", SHORT), body: "3" },
  // `unstaged` to an app that names its hosts, with a name under `localhost`: the part before
  // `.localhost`, `seller-desk`, is read as a name, where `localhost` itself is matched alone.
  "unstaged-subdomain": { configuration: "api", request: hosted("/unstaged11?a=1&b=2", SUBDOMAIN), body: "3" },
  // `get` to the same app with `Host: 127.0.0.1` and the port, as a load generator on the same
  // host names it (HttpArena's connection profiles send this host): an IPv4 address, which the
  // app answers to as it is written. And with `10.0.0.7`, an address on a private network, as a
  // client in another container or on the same LAN names it: read as an address part by part.
  "get-ip": { configuration: "api", request: hosted("/baseline11?a=1&b=2", "127.0.0.1"), body: "3" },
  "get-ip-other": { configuration: "api", request: hosted("/baseline11?a=1&b=2", "10.0.0.7"), body: "3" },
  // `unstaged` with two fields a traced service client adds, names the connection leaves to
  // `http` to read and then classes for a planned read on every request.
  "unstaged-fields": { configuration: "api", request: get("/unstaged11?a=1&b=2", FIELDS), body: "3" },
  // `unstaged` and `pipeline` to an app whose policy says `hsts`: each answer carries the
  // policy's `Strict-Transport-Security` too.
  "unstaged-hsts": { configuration: "api-hsts", request: get("/unstaged11?a=1&b=2"), body: "3", hsts: HSTS },
  "pipeline-hsts": { configuration: "api-hsts", request: get("/pipeline"), body: "ok", hsts: HSTS },
  media: { configuration: "answers", request: get("/media"), type: "application/octet-stream", body: "ok" },
  "media-stream": { configuration: "answers", request: get("/media-stream"), type: "application/octet-stream", body: "st" },
  json: { configuration: "answers", request: get("/json"), type: "application/json", body: "42" },
  "json-prose": { configuration: "prose", request: get("/json-prose"), type: "application/json", body: JSON.stringify(descriptions) },
  "json-read-host": { ...jsonRead, request: get("/read/7") },
  "json-read-curl": { ...jsonRead, request: get("/read/7", ["User-Agent: curl/8.23.0", "Accept: */*"]) },
  // docs/guide/deploy.md#nginx, location /: preserve Host, add the client address, and send
  // neither Connection nor Upgrade upstream for this curl request.
  "json-read-nginx": { ...jsonRead, request: get("/read/7", [
    "X-Forwarded-For: 192.0.2.7", "User-Agent: curl/8.23.0", "Accept: */*",
  ]) },
  "json-read-node": { ...jsonRead, request: nodeRead() },
  // Node's head with its coding offer, then a bearer token, as an authenticated app's `fetch`
  // sends it: a credential the plan admits, sent after every other admitted name.
  "json-read-node-auth": { ...jsonRead, request: nodeRead(["Authorization: Bearer probe"]) },
  // The same head with an app's own key instead: a name outside the plan's list, sent last.
  "json-read-node-apikey": { ...jsonRead, request: nodeRead(["X-Api-Key: probe"]) },
  "json-read-browser": { ...jsonRead, request: firefoxRead("*/*", browserEncoding, "u=0") },
  "json-read-corten": { ...jsonRead, request: firefoxRead("application/json", browserEncoding, "u=4") },
  "json-read-identity": { ...jsonRead, request: firefoxRead("application/json", "identity", "u=4") },
  // The browser head with its coding offer, then a credential the plan admits, sent after
  // every other admitted name.
  "json-read-browser-cookie": { ...jsonRead, request: firefoxRead("*/*", browserEncoding, "u=0", ["Cookie: probe=1"]) },
  // curl's fields, then one outside the admitted list: the plan reads them all and declines last.
  "json-read-api-key": { ...jsonRead, request: get("/read/7", ["User-Agent: curl/8.23.0", "Accept: */*", "X-Api-Key: probe"]) },
  // The wire test's wide head: fifteen admitted names after `Host`, more than a staged answer's
  // twelve header slots, so each planned answer gives up the decoded map with its request.
  "json-read-wide": { ...jsonRead, request: get("/read/7", [
    "User-Agent: curl/8.23.0", "Accept: */*", "Accept-Language: en", "Cache-Control: no-cache", "Pragma: no-cache",
    "Referer: http://localhost/", "Priority: u=4", "Sec-Fetch-Dest: empty", "Sec-Fetch-Mode: cors",
    "Sec-Fetch-Site: same-origin", "Sec-Fetch-User: ?1", "Sec-CH-UA: \"Chromium\"", "Sec-CH-UA-Mobile: ?0",
    "Sec-CH-UA-Platform: \"Windows\"", "X-Forwarded-For: 192.0.2.7",
  ]) },
  // A buffered JSON write: a client with no Origin (not a browser), then a same-origin page's
  // Origin, which the same-origin check compares with Host. The stages check both on every write.
  "json-write": { ...jsonWritten, request: jsonWrite(() => []) },
  "json-write-origin": { ...jsonWritten, request: jsonWrite((port) => [`Origin: http://localhost:${port}`]) },
  // Another site's write, which the same-origin check refuses (403): the stages answer it.
  "json-write-cross-site": {
    configuration: "json-read", status: 403, type: "application/problem+json",
    body: '{"title":"Forbidden","status":403,"detail":"Cross-site request refused."}',
    request: jsonWrite(() => ["Origin: https://elsewhere.test"]),
  },
  // A session cookie, which neither reader can read: the write plan admits it.
  "json-write-cookie": { ...jsonWritten, request: jsonWrite(() => ["Cookie: probe=1"]) },
  // curl's fields, the write's own, then one outside the admitted list: the plan reads every
  // field before it declines and takes the ordinary stages, the declined control.
  "json-write-api-key": {
    ...jsonWritten, request: jsonWrite(() => ["User-Agent: curl/8.23.0", "Accept: */*"], () => ["X-Api-Key: probe"]),
  },
  // A same-origin `fetch` POST with a session cookie, in Firefox's field order, with the
  // read rows' Firefox 159 fields: its coding offer is negotiated once by the planned writer
  // (the two-byte body is below the compression threshold).
  "json-write-browser": { ...jsonWritten, request: jsonWrite((port) => [
    "User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:159.0) Gecko/20100101 Firefox/159.0",
    "Accept: */*", "Accept-Language: en-US", `Accept-Encoding: ${browserEncoding}`, `Referer: http://localhost:${port}/`,
  ], (port) => [
    `Origin: http://localhost:${port}`, "Connection: keep-alive", "Cookie: probe=1", "Sec-Fetch-Dest: empty",
    "Sec-Fetch-Mode: cors", "Sec-Fetch-Site: same-origin", "Priority: u=0",
  ]) },
  // A JSON body of no fixed shape, read whole as a `Value` (`Json<serde_json::Value>`) by a
  // handler that takes nothing else, which answers how many records the document holds. With
  // jemalloc's default thread cache its count steps with what startup allocated (README.md, The
  // allocator).
  "json-value": {
    configuration: "json-value", type: "application/json", body: String(VALUE_RECORDS), wideCache: true,
    request: post("/value/count", "application/json", VALUE_WIRE),
  },
  // `post` from a traced service client, with `FIELDS` after `Host`: a `String` write whose
  // request no planned write admits, so it takes the stages whatever plan `post` takes.
  "post-fields": { configuration: "api", request: post("/baseline11?a=1&b=2", "text/plain", "20", false, FIELDS), body: "23" },
  // `post` from curl with an app's own key after its type and length, as `json-write-api-key`
  // sends it: a name outside the plan's list, sent last, which the write declines from the
  // connection's note of the names however late it comes.
  "post-api-key": {
    configuration: "api", body: "23",
    request: post("/baseline11?a=1&b=2", "text/plain", "20", false, ["User-Agent: curl/8.23.0", "Accept: */*"], ["X-Api-Key: probe"]),
  },
  // `post` with a client's coding offer: the planned writer applies the negotiated coding, the
  // two-byte answer remaining below the compression threshold.
  "post-coding": { configuration: "api", request: post("/baseline11?a=1&b=2", "text/plain", "20", false, ["Accept-Encoding: gzip, deflate"]), body: "23" },
  "cookie-path": {
    configuration: "response-fields", request: get("/cookie-path"), body: "1",
    setCookie: "a=1; Path=/caf%C3%A9; SameSite=Lax; HttpOnly; Secure",
  },
  "redirect-target": {
    configuration: "response-fields", request: get("/redirect-target"), status: 301, body: "",
    location: "/caf\u00e9?city=Z\u00fcrich",
  },
  "rebuilt-json": { configuration: "rebuilt", request: get("/rebuilt-json"), type: "application/json", body: "42" },
  "static-get": { configuration: "static", request: get(FILE_URL), type: "text/vtt; charset=utf-8", body: FILE_BODY },
  "static-range": { configuration: "static", request: get(FILE_URL, [FILE_RANGE]), status: 206, type: "text/vtt; charset=utf-8", body: FILE_PART },
  "static-match-range": { configuration: "static", request: get(FILE_URL, [FILE_RANGE, `If-Match: ${FILE_TAG}`]), status: 206, type: "text/vtt; charset=utf-8", body: FILE_PART },
  "static-stale-range": { configuration: "static", request: get(FILE_URL, [FILE_RANGE, 'If-Match: "stale"']), status: 412, body: "" },
  "static-match-range-pass": { configuration: "static-pass", request: get(FILE_URL, [FILE_RANGE, `If-Match: ${FILE_TAG}`]), status: 206, type: "text/vtt; charset=utf-8", body: FILE_PART },
  "static-match-unsatisfiable": { configuration: "static", request: get(FILE_URL, ["Range: bytes=4096-", `If-Match: ${FILE_TAG}`]), status: 416, body: "" },
  "static-304-identity": { configuration: "static", request: get(FILE_URL, [`If-None-Match: ${FILE_TAG}`]), status: 304, body: "" },
  "static-304-identity-pass": { configuration: "static-pass", request: get(FILE_URL, [`If-None-Match: ${FILE_TAG}`]), status: 304, body: "" },
  "static-304-zstd": { configuration: "static", request: get(FILE_URL, [`If-None-Match: W/${FILE_TAG}`, "Accept-Encoding: zstd"]), status: 304, body: "" },
  "static-304-zstd-pass": { configuration: "static-pass", request: get(FILE_URL, [`If-None-Match: W/${FILE_TAG}`, "Accept-Encoding: zstd"]), status: 304, body: "" },
  "screen-json": { configuration: "screen", request: get("/listing", ["Accept: application/json"]), type: "application/json", body: '{"title":"Listing","data":{"name":"Ashen"}}' },
  "post-chunked": {
    configuration: "api", body: "123456789123456792",
    request: postChunks(chunkedBody(digits, chunks)),
  },
  "post-chunked-extensions": {
    configuration: "api", body: "123456789123456792",
    request: postChunks(chunkedBody(digits, chunks, true)),
  },
  "get-10": { configuration: "api", keep10: true, request: get("/baseline11?a=1&b=2", ["Connection: keep-alive"], "1.0"), body: "3" },
  "options-star": {
    configuration: "api", status: 204, allow: "GET,HEAD,POST,OPTIONS", body: "",
    request: (port) => Buffer.from(`OPTIONS * HTTP/1.1\r\nHost: localhost:${port}\r\n\r\n`),
  },
  "connect-tunnel": {
    configuration: "api", turnover: "close", status: 501, body: "Not implemented.",
    request: (port) => Buffer.from(`CONNECT localhost:${port} HTTP/1.1\r\nHost: localhost:${port}\r\nConnection: close\r\n\r\n`),
  },
  "connect-portless": {
    configuration: "api", turnover: "close", status: 400, body: "Bad request.", type: "text/plain; charset=utf-8",
    request: (port) => Buffer.from(`CONNECT localhost HTTP/1.1\r\nHost: localhost:${port}\r\nConnection: close\r\n\r\n`),
  },
  "empty-leading-lines": {
    configuration: "api", turnover: "close", body: "3",
    request: (port) => Buffer.concat([Buffer.from("\r\n".repeat(34)), get("/baseline11?a=1&b=2", ["Connection: close"])(port)]),
  },
  "long-method-head": {
    configuration: "short-head", turnover: "close", status: 431, body: "",
    // Fill the head without leaving bytes unread when the server closes.
    request: () => Buffer.alloc(300, "A"),
  },
  "short-method-head": {
    configuration: "short-head", turnover: "close", status: 431, body: "",
    request: () => Buffer.from(`${"A".repeat(20)} /${"x".repeat(278)}`),
  },
  "post-long-many-fields": {
    configuration: "short-head", turnover: "close", afterPost: true, status: 431, body: "",
    request: postThenLong((port) => ` / HTTP/1.1\r\nHost: localhost:${port}\r\n${Array.from({ length: 101 }, (_, i) => `x-${i}: 1\r\n`).join("")}\r\n`),
  },
  "post-long-method-byte": {
    configuration: "short-head", turnover: "close", afterPost: true, status: 400, body: "",
    request: postThenLong(() => "\x01 / HTTP/1.1\r\n\r\n"),
  },
  "many-request-fields": {
    configuration: "api", turnover: "close", status: 431, body: "",
    request: get("/", Array.from({ length: 100 }, (_, i) => `x-${i}: 1`)),
  },
};

off["unstaged-any-long-split"] = { .../** @type {Case} */ (off["unstaged-any-long"]), split: true };
off.close = { configuration: "switch", turnover: "close", request: get("/socket", ["Connection: close"]), body: "ok" };
off.switch = {
  configuration: "switch", turnover: "switch", body: "\x88\x00",
  request: get("/socket", ["Connection: upgrade", "Upgrade: websocket", "Sec-WebSocket-Version: 13", "Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ=="]),
};
off["get-log"] = { .../** @type {Case} */ (off.get), accessLog: true };

/**
 * The cases also sent with `App::own_http1` on, each as `<case>-own`, with the same request:
 * those Corten's own connection changes most, the bare `get`, `unstaged` and `pipeline`
 * and the two with a browser's lines, the head longer than its first read of 2,560 bytes, and
 * both body framings, including chunk extensions, the server-level OPTIONS and CONNECT cases,
 * the connection-turnover pair, and the kept HTTP/1.0 GET.
 */
export const OWN = ["get", "post", "unstaged", "pipeline", "get-browser", "page-browser", "unstaged-any-long", "unstaged-any-long-split",
  "post-chunked", "post-chunked-extensions", "close", "switch", "get-10", "options-star", "connect-tunnel", "connect-portless",
  "empty-leading-lines", "long-method-head", "short-method-head", "post-long-many-fields", "post-long-method-byte", "many-request-fields"];

/** The two connections intentionally differ before a request line (docs/design.md#choice-own-http1).
 * @type {Readonly<Record<string, Pick<Case, "status" | "body">>>} */
const ownAnswer = {
  "empty-leading-lines": { status: 400, body: "" },
  "long-method-head": { status: 501, body: "" },
  "post-long-many-fields": { status: 501, body: "" },
  "post-long-method-byte": { status: 501, body: "" },
};

const parkedRefusals = new Set(["empty-leading-lines", "long-method-head", "short-method-head", "many-request-fields"]);

/** Every case: switch-off first, then switch-on. @type {Record<string, Case>} */
const historicalCases = {
  ...off,
  ...Object.fromEntries(OWN.map((name) => [`${name}-own`, {
    .../** @type {Case} */ (off[name]), ...ownAnswer[name], own: /** @type {const} */ (true),
    ...(parkedRefusals.has(name) && { parkedFin: /** @type {const} */ (true) }),
  }])),
  // gzip takes the tie up to 16 KiB; a build that predates that change answers Brotli, which
  // release-differences.mjs selects from the measured commit's history.
  "json-compressed-own": {
    configuration: "planned-json", own: true, request: get("/json/50?m=1", ["Accept-Encoding: gzip, br"]),
    type: "application/json", encoding: "gzip",
    body: JSON.stringify(Array.from({ length: 50 }, (_, id) => ({ id, name: "A row of the JSON listing", marker: 1 }))),
  },
  "get-handed-own": { .../** @type {Case} */ (off.get), own: true, before: "post" },
  "get-10-log-own": { .../** @type {Case} */ (off["get-10"]), own: true, accessLog: true },
  "reset-own": { .../** @type {Case} */ (off.get), own: true, turnover: "reset" },
  "unsendable-head-own": { configuration: "unsendable-head", own: true, turnover: "no-answer", request: get("/unsendable-head"), body: "" },
  "quiet-timeout-own": { configuration: "quiet", own: true, turnover: "close", quiet: "1.1", request: get("/wait"), status: 503, body: "" },
  "quiet-timeout-10-own": { configuration: "quiet", own: true, turnover: "close", quiet: "1.0", request: get("/wait", [], "1.0"), status: 503, body: "" },
  "idle-feed-own": { configuration: "idle-feed", own: true, turnover: "close", request: get("/feed"), body: "D\r\nretry: 1000\n\n\r\n" },
  "half-close-reply-own": { configuration: "fin-reply", own: true, turnover: "close", replyAfterFin: true, request: get("/wait"), type: "text/plain; charset=utf-8", body: "waited" },
  "abandoned-upload-cap-own": {
    configuration: "discard", own: true, turnover: "close", discardUpload: true, status: 503, body: "",
    request: (port) => { const { head, first, tail } = abandonedUpload(port, true); return Buffer.concat([head, first, tail]); },
  },
  "closing-drain-own": {
    configuration: "switch", own: true, turnover: "close", closingDrain: true, body: "ok",
    request: (port) => { const { head, tail } = closingPipeline(port); return Buffer.from(head + tail); },
  },
  // One admitted `CONNECT` a connection, whose tunnel writes four bytes and drops the stream.
  "tunnel-own": {
    configuration: "tunnel", own: true, turnover: "tunnel", body: "open",
    request: (port) => Buffer.from(`CONNECT localhost:${port} HTTP/1.1\r\nHost: localhost:${port}\r\n\r\n`),
  },
  "body-reset-own": {
    configuration: "api", own: true, turnover: "close", bodyReset: true, body: "",
    request: (port) => { const { head, first } = resetUpload(port); return Buffer.concat([head, first]); },
  },
  "stalled-offer-own": {
    configuration: "stalled-offer", own: true, turnover: "close", stalledOffer: true,
    request: offerRequests, body: "", type: "text/plain; charset=utf-8",
  },
  "text-planned": { configuration: "planned-text", request: get("/baseline11?a=1&b=2"), body: "3" },
  "text-planned-cookie": { configuration: "planned-text", request: get("/baseline11?a=1&b=2", ["Cookie: probe=1"]), body: "3" },
  // A route that names one stage it goes without (docs/router-layers.md, steps 5 and 6), each counted
  // against the same route keeping it on a commit without words (probe/src/words.rs): an API
  // handler that waits once, without the deadline; a short answer to a browser's coding offer,
  // without compression; the `get` and `post` requests to an API that names an allowed origin,
  // without it; and the `text` request outside an API, without the error page.
  "words-deadline": { configuration: "words-api", request: get("/wait?a=1&b=2"), body: "3" },
  "words-compression": { configuration: "words-api", request: get("/coded?a=1&b=2", [`Accept-Encoding: ${browserEncoding}`]), body: "3" },
  "words-origins": { configuration: "words-cors", request: get("/baseline11?a=1&b=2"), body: "3" },
  "words-write": { configuration: "words-write", request: post("/baseline11?a=1&b=2", "text/plain", "20"), body: "23" },
  "words-error-pages": { configuration: "words-pages", request: get("/text"), body: "ok" },
  // A page route that reads the visitor's address with `ClientIp` and answers a `Relay`
  // (probe/src/relay.rs), whose body is the address, so an answer made without it is refused. The
  // address makes the answer the visitor's own.
  "relay-client": { configuration: "relay", request: get("/old"), type: "text/plain; charset=utf-8", cache: "private, no-cache", body: "127.0.0.1" },
  // A relay of every path under a prefix, with the visitor's cookie, which says `unchecked_origin`
  // where the commit has it: the path is read as another server may. Its body is the cookie, which is
  // held from the app's code until the handler has it where the request is a write.
  "relay-unchecked": { configuration: "relay", request: get("/left/account/orders", ["Cookie: session=1"]), type: "text/plain; charset=utf-8", cache: "private, no-cache", body: "session=1" },
  "relay-unchecked-post": { configuration: "relay", request: post("/left/account/orders", "text/plain", "20", false, ["Cookie: session=1"]), type: "text/plain; charset=utf-8", cache: "private, no-cache", body: "session=1" },
  // Corten's connection with no `App` around it (`Server::serve_on`), where the commit's Corten
  // has `Server`: a tower service of the probe's own, which reads nothing of the request and
  // answers `ok`, so the count is the connection's; and the `get` request to the `api`
  // configuration's router, taken out of its app with `App::router`, so it is counted against
  // `get`, the same routes served as an app. A `Server` has no `App::own_http1` to turn.
  "server-tower-get": { configuration: "server-tower", request: get("/pipeline"), body: "ok" },
  "server-router-get": { configuration: "server-router", request: get("/baseline11?a=1&b=2"), body: "3" },
  // The same app on the server it gives (`app.server().serve_on(listeners, app, stop)`), where the
  // commit's Corten has `App::server`, and on `serve_on` where it has not: counted against `get`.
  "server-app-get": { configuration: "server-app", request: get("/baseline11?a=1&b=2"), body: "3" },
  // The same routes with no app, `Router::of`; `server-app` again on a commit without it.
  "server-alone-get": { configuration: "server-alone", request: get("/baseline11?a=1&b=2"), body: "3" },
  // One handler with no router (`corten::service`) and the floor around it (`stage::Floor`): a
  // read, which has the host check, and a write, which has the same-origin check too. The tower
  // service of `server-tower` on a commit without them.
  "floor-get": { configuration: "server-floor", request: get("/pipeline"), body: "ok" },
  "floor-post": { configuration: "server-floor", request: post("/pipeline", "text/plain", "20"), body: "ok" },
  // The same app inside a tower layer that does nothing (`App::layer`): what the layer's place
  // around the router costs a request.
  "layer-get": { configuration: "api-layer", request: get("/baseline11?a=1&b=2"), body: "3" },
  // The same app, whose API has one middleware that passes the request on (`Api::middleware`).
  "middleware-get": { configuration: "api-middleware", request: get("/baseline11?a=1&b=2"), body: "3" },
};

/** Keep every reading slot, with the native request oracle and trace controls for each row. */
const nativeCases = Object.fromEntries(Object.entries(historicalCases).map(([name, scenario]) => [
  name, scenario.own ? scenario : historicalCases[`${name}-own`] ?? { ...scenario, own: /** @type {const} */ (true) },
]));
/** @param {boolean} native */
export const casesFor = (native) => native ? nativeCases : historicalCases;
export let cases = historicalCases;

/** @param {boolean} native */
export function selectConnection(native) {
  cases = casesFor(native);
}

/** At pipeline depth, omit incompatible defaults but refuse an explicitly named incompatible case.
 * @param {string | undefined} list @param {number} depth */
export function countCases(list, depth) {
  const names = list === undefined ? Object.keys(cases) : named(list);
  if (depth === 1) return names;
  const fits = (/** @type {string} */ name) => !cases[name]?.split && !cases[name]?.turnover && !cases[name]?.keep10;
  if (list === undefined) return names.filter(fits);
  const incompatible = names.find((name) => !fits(name));
  if (incompatible) {
    const test = cases[incompatible];
    const why = test?.keep10 ? "does not pipeline HTTP/1.0" : test?.split ? "sends one split head at a time" : "sends one request per connection";
    throw new Error(`${incompatible} ${why}`);
  }
  return names;
}

/** The cases a list names, or an error naming the one that is not a case. @param {string} list */
export function named(list) {
  const names = list.split(",");
  for (const name of names) if (!Object.hasOwn(cases, name)) throw new Error(`no case ${JSON.stringify(name)}; the cases are ${Object.keys(cases).join(", ")}`);
  return names;
}

/**
 * What is wrong with an answer to a case, or null when it is the answer the case must get: a
 * matching status, the case's headers and encoding, and exactly the expected bytes.
 * @param {string} name @param {Buffer} answer @returns {string | null}
 * @param {Parameters<typeof checkAnswer>[1]} [expected]
 */
export function unexpected(name, answer, expected = /** @type {typeof cases[string]} */ (cases[name])) {
  return checkAnswer(name, expected, answer);
}

// Before recording a conditional 304, prove both whole-file controls select that
// representation, including the decompressed bytes for a zstd-only offer.
export const fileControl = (/** @type {number} */ port, /** @type {boolean} */ zstd, stale = false) =>
  get(FILE_URL, [...(stale ? ['If-None-Match: "stale"'] : []), ...(zstd ? ["Accept-Encoding: zstd"] : [])])(port);

export function unexpectedFileControl(/** @type {Buffer} */ answer, /** @type {boolean} */ zstd) {
  return checkAnswer(zstd ? "static-304-zstd-control" : "static-get", {
    body: FILE_BODY, type: "text/vtt; charset=utf-8", ...(zstd && { encoding: "zstd" }),
  }, answer);
}

/** @param {Buffer} answer */
export function unexpectedScreenDocument(answer) {
  return checkAnswer("screen document", { type: "text/html; charset=utf-8", body: LISTING }, answer);
}

/** Each occurrence, including empty values; continuations belong to the preceding field.
 * @param {string} head @param {string} field lowercase field name with its colon */
function fieldValues(head, field) {
  return head.replace(/\r\n[ \t]+/g, " ").split("\r\n")
    .filter((line) => line.slice(0, field.length).toLowerCase() === field)
    .map((line) => line.slice(field.length).replace(/^[ \t]+|[ \t]+$/g, ""));
}

/** @param {string} head */
const hasFraming = (head) => fieldValues(head, "content-length:").length > 0 || fieldValues(head, "transfer-encoding:").length > 0;

/** @param {string} head */
const hasValidFields = (head) => head.split("\r\n").slice(1).every((line) => /^[!#$%&'*+.^_`|~0-9A-Za-z-]+:/.test(line));

/** Check the canonical IMF-fixdate spelling, including the weekday and calendar date.
 * @param {string} value */
function isImfFixdate(value) {
  // ECMAScript Date does not parse leap seconds. Check the spelling against second 59.
  const date = value.replace(/23:59:60 GMT$/, "23:59:59 GMT");
  return date.length === 29 && new Date(date).toUTCString() === date;
}

/** @param {string} name @param {Pick<Case, "body" | "encoding" | "type" | "keep10" | "turnover" | "quiet" | "replyAfterFin" | "closingDrain" | "discardUpload" | "cache" | "allow" | "setCookie" | "cookies" | "location" | "hsts"> & { status?: number, fileTag?: string }} expected @param {Buffer} answer
 * @param {{ kept?: boolean, saved?: boolean }} [options] */
function checkAnswer(name, { body, encoding, type, keep10, turnover, quiet, replyAfterFin, closingDrain, discardUpload, status = turnover === "switch" ? 101 : 200, cache, allow, setCookie, cookies, location, hsts, fileTag }, answer, { kept = false, saved = false } = {}) {
  if (turnover === "no-answer") return answer.length === 0 ? null : "expected no answer bytes";
  const end = answer.indexOf("\r\n\r\n");
  if (end === -1) return "not a whole answer head";
  const head = answer.latin1Slice(0, end);
  const version = quiet ?? (keep10 ? "1.0" : "1.1");
  if (!head.startsWith(`HTTP/${version} ${status} `)) return `not a ${status}: ${head.split("\r\n")[0]}`;
  const file = name.startsWith("static-");
  const compressedJson = name === "json-compressed-own";
  kept ||= file || compressedJson || turnover === "reset" || setCookie !== undefined || location !== undefined;
  if ((kept || replyAfterFin || closingDrain || (status !== 200 && status !== 101)) && !hasValidFields(head)) return "invalid response header field name";
  if ((file || replyAfterFin || closingDrain || discardUpload) && head.split("\r\n").some((line) => /[\x00-\x08\x0a-\x1f\x7f]/.test(line))) return "invalid response header byte";
  const one = (/** @type {string} */ field, /** @type {string} */ value, insensitive = false) => {
    const values = fieldValues(head, field);
    return values.length === 1 && (insensitive ? values[0]?.toLowerCase() : values[0]) === value;
  };
  if (file) {
    const tag = fileTag ?? (name.startsWith("static-304-zstd") ? "W/" + FILE_TAG : FILE_TAG);
    if (status === 416 ? fieldValues(head, "etag:").length : !one("etag:", tag)) return "wrong file tag";
    if (fieldValues(head, "accept-ranges:").length) return "unexpected Accept-Ranges on a static file";
    const range = status === 416 ? "bytes */3520" : status === 206 ? "bytes 157-1180/3520" : undefined;
    if (range ? !one("content-range:", range) : fieldValues(head, "content-range:").length) return "wrong Content-Range";
    const cache = status === 412 ? "private, no-store" : status === 416 ? "private, no-cache" : "no-cache";
    if (!one("cache-control:", cache)) return "wrong file cache policy";
    if ((status === 206 || status === 304) && !one("vary:", "accept-encoding", true)) return "wrong file Vary";
    if (status === 304) {
      const dates = fieldValues(head, "date:");
      const date = dates.length === 1 ? dates[0] : undefined;
      if (date === undefined || !(saved && date === "-") && !isImfFixdate(date)) return "expected a single IMF-fixdate Date on a static 304";
      if (hasFraming(head) || answer.length !== end + 4) return "not the file's bodyless revalidation";
    }
  }
  const closes = () => fieldValues(head, "connection:").some((value) =>
    value.split(",").some((token) => token.trim().toLowerCase() === "close"));
  if (setCookie !== undefined && !one("set-cookie:", Buffer.from(setCookie).toString("latin1"))) return "wrong or duplicate Set-Cookie";
  if (cookies !== undefined && !one("corten-cookies:", cookies)) return "the answer does not say it changed a cookie";
  if (location !== undefined && !one("location:", Buffer.from(location).toString("latin1"))) return "wrong or duplicate Location";
  if (hsts === null && fieldValues(head, "strict-transport-security:").length) return "unexpected Strict-Transport-Security";
  if (typeof hsts === "string" && !one("strict-transport-security:", hsts)) return "wrong or duplicate Strict-Transport-Security";
  if (turnover === "switch") {
    if (!one("connection:", "upgrade", true)) return "expected a single Connection: upgrade";
    if (!one("upgrade:", "websocket", true)) return "expected a single Upgrade: websocket";
    if (!one("sec-websocket-accept:", "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=")) return "wrong or duplicate Sec-WebSocket-Accept";
    if (fieldValues(head, "sec-websocket-protocol:").length) return "unsolicited Sec-WebSocket-Protocol";
    if (fieldValues(head, "sec-websocket-extensions:").length) return "unsolicited Sec-WebSocket-Extensions";
    if (hasFraming(head)) return "a 101 cannot frame HTTP content";
  } else if (turnover === "tunnel") {
    // RFC 9110 9.3.6: the bytes behind a 2xx to CONNECT are the tunnel's, not its content.
    if (hasFraming(head)) return "a 2xx to CONNECT cannot frame HTTP content";
    if (fieldValues(head, "connection:").length) return "unexpected Connection field on an open tunnel";
  } else if (status === 204) {
    if (hasFraming(head) || answer.length !== end + 4) return "a 204 cannot frame or carry HTTP content";
    const methods = fieldValues(head, "allow:");
    if (methods.length !== 1 || methods[0]?.split(",").map((method) => method.trim()).join(",") !== allow) return `expected a single Allow with ${allow}`;
  } else if (status === 304) {
    if (kept && closes()) return "unexpected Connection: close on a kept connection";
  } else if (kept || keep10 || turnover === "close" || status >= 400) {
    if (quiet === "1.0") {
      if (fieldValues(head, "connection:").length) return "unexpected Connection field on an HTTP/1.0 quiet timeout";
    } else if (replyAfterFin) {
      if (fieldValues(head, "connection:").length) return "unexpected Connection field on a half-closed reply";
    } else if (keep10 || turnover === "close") {
      const connection = keep10 ? "keep-alive" : "close";
      if (!one("connection:", connection, true)) return `expected a single Connection: ${connection}`;
    } else if (closes()) {
      return "unexpected Connection: close on a kept connection";
    }
    if (!one("content-length:", String(answer.length - end - 4)) || fieldValues(head, "transfer-encoding:").length) return "not one whole Content-Length answer and no more";
  }
  if ((quiet || discardUpload) && !one("cache-control:", "private, no-store")) return "not the quiet timeout's Cache-Control";
  if (cache !== undefined && !one("cache-control:", cache)) return "wrong Cache-Control";
  if (compressedJson && !one("vary:", "accept-encoding", true)) return "wrong compressed JSON Vary";
  if (type !== undefined) {
    const types = fieldValues(head, "content-type:");
    if (types.length !== 1 || types[0] !== type) return `expected a single Content-Type of ${type}`;
  }
  if (name === "page-public") {
    if (/^age:/im.test(head)) return "a kept public page (Age header)";
    const policy = head.split("\r\n").filter((line) => /^cache-control:/i.test(line));
    if (policy.length !== 1 || !/^cache-control:[ \t]*public, max-age=60[ \t]*$/i.test(policy[0] ?? "")) return "not the public page's Cache-Control";
  }
  if (/^content-encoding:/im.test(head)) {
    const codings = fieldValues(head, "content-encoding:");
    if (codings.length !== 1) return "expected a single Content-Encoding field";
    const [coding] = codings;
    if (!coding || /[\s,]/.test(coding)) return "expected one Content-Encoding coding";
    if (coding !== encoding) return `Content-Encoding ${coding}, not ${encoding ?? "none"}`;
  } else if (encoding !== undefined) return `Content-Encoding none, not ${encoding}`;
  let bytes = answer.subarray(end + 4);
  if (encoding === "zstd") {
    // Node's zlib has zstd from 22.15; the repository's .node-version is later.
    if (typeof zlib.zstdDecompressSync !== "function") throw new Error(`${name}: this Node's zlib has no zstd to read the answer with (22.15 or later has)`);
  }
  if (encoding !== undefined) {
    try {
      bytes = encoding === "zstd" ? zlib.zstdDecompressSync(bytes)
        : encoding === "gzip" ? zlib.gunzipSync(bytes) : zlib.brotliDecompressSync(bytes);
    } catch (error) {
      return `not a ${encoding} body: ${/** @type {Error} */ (error).message}`;
    }
  }
  const sent = bytes.latin1Slice();
  if (typeof body === "string" ? sent !== body : !body.test(sent)) return `not the body of ${name}: ${JSON.stringify(sent.slice(0, 80))}`;
  return null;
}

/** Splits a connection's answers at their Content-Length or the end of a 204 head. */
export class Answers {
  #bodyless304;
  // Other consumers (including placement) have their own rules for admitting a 304.
  constructor({ bodyless304 = false } = {}) { this.#bodyless304 = bodyless304; }

  #unread = Buffer.alloc(0);

  /** Whether the connection has read bytes that do not yet make a whole answer. */
  get pending() { return this.#unread.length > 0; }

  /** The answers `chunk` completes, in order. @param {Buffer} chunk @returns {Buffer[]} */
  push(chunk) {
    this.#unread = this.#unread.length === 0 ? chunk : Buffer.concat([this.#unread, chunk]);
    const whole = [];
    for (;;) {
      const end = this.#unread.indexOf("\r\n\r\n");
      if (end < 0) return whole;
      const head = this.#unread.latin1Slice(0, end);
      if (/^HTTP\/1\.[01] 204 /.test(head) || (this.#bodyless304 && /^HTTP\/1\.[01] 304 /.test(head))) {
        if (!hasValidFields(head)) throw new Error("invalid response header field name");
        if (hasFraming(head))
          throw new Error(`a ${head.slice(9, 12)} cannot frame HTTP content`);
        whole.push(this.#unread.subarray(0, end + 4));
        this.#unread = this.#unread.subarray(end + 4);
        continue;
      }
      const length = /^content-length:[ \t]*(\d+)[ \t]*$/im.exec(head);
      if (!length) throw new Error(`an answer without Content-Length:\n${head}`);
      const size = end + 4 + Number(length[1]);
      if (this.#unread.length < size) return whole;
      whole.push(this.#unread.subarray(0, size));
      this.#unread = this.#unread.subarray(size);
    }
  }
}

/** Verify an entire capture before masking each HTTP head independently.
 * @param {string} name @param {Buffer} bytes
 * @param {Omit<Case, "status"> & { status?: number }} [expected] A paired run may name a source-selected historical expectation.
 * @param {{ live?: boolean }} [options] A live capture cannot supply a previously masked Date. */
export function recorded(name, bytes, expected = cases[name], { live = false } = {}) {
  // FIN cuts the subscription, not a finished chunked response. Never pass this exception
  // to the ordinary complete-answer parser.
  if (expected?.configuration === "idle-feed") {
    const end = bytes.indexOf("\r\n\r\n");
    const head = bytes.latin1Slice(0, end);
    const dates = fieldValues(head, "date:");
    if (end < 0 || !head.startsWith("HTTP/1.1 200 OK\r\n") || !hasValidFields(head) ||
        head.split("\r\n").some(line => /[\x00-\x08\x0a-\x1f\x7f]/.test(line)) ||
        dates.length !== 1 || !(isImfFixdate(dates[0]) || (!live && dates[0] === "-")) ||
        fieldValues(head, "content-type:").join() !== "text/event-stream" ||
        fieldValues(head, "transfer-encoding:").join() !== "chunked" ||
        ["content-length:", "content-encoding:", "connection:"].some(field => fieldValues(head, field).length) ||
        bytes.latin1Slice(end + 4) !== expected.body) return { bytes, why: "not one idle feed opening chunk" };
    return { bytes: masked(bytes, true), why: null };
  }
  if (expected?.turnover === "no-answer") return { bytes, why: checkAnswer(name, expected, bytes) };
  if (expected?.bodyReset) return { bytes, why: bytes.equals(Buffer.from(CONTINUE)) ? null : "not one exact 100 Continue before the reset" };
  if (expected?.turnover === "switch" || expected?.turnover === "tunnel") {
    const why = unexpected(name, bytes, expected);
    return { why, bytes: why ? bytes : masked(bytes) };
  }
  // An HTTP/1.1 quiet wait behind a FIN: a build that probes the client sends one `100 Continue`
  // ahead of its 503 (docs/design.md#own-http1-fin-probe); one that does not sends none.
  const probed = expected?.quiet === "1.1" && bytes.subarray(0, CONTINUE.length).equals(Buffer.from(CONTINUE));
  const interim = expected?.discardUpload || probed ? Buffer.from(CONTINUE) : undefined;
  if (interim && !bytes.subarray(0, interim.length).equals(interim)) return { bytes, why: "not one exact 100 Continue before the final answer" };
  const rest = interim ? bytes.subarray(interim.length) : bytes;
  if (expected?.quiet && rest.subarray(0, CONTINUE.length).equals(Buffer.from(CONTINUE))) {
    return { bytes, why: expected.quiet === "1.1" ? "more than one 100 Continue before the 503" : "a 100 Continue sent to an HTTP/1.0 request" };
  }
  const reader = new Answers({ bodyless304: expected?.status === 304 });
  const frames = reader.push(rest);
  const count = expected?.stalledOffer ? OFFER_REPLIES : expected?.afterPost ? 2 : 1;
  if (frames.length !== count || reader.pending) {
    return { bytes, why: expected?.stalledOffer ? `expected ${OFFER_REPLIES} complete answers and no more`
      : count === 2 ? "expected two complete answers and no more" : "not one whole answer and no more" };
  }
  if (expected?.stalledOffer) {
    for (const [i, frame] of frames.entries()) {
      const why = checkAnswer(name, { ...expected, replyAfterFin: true, body: String(i + 1) }, frame);
      if (why) return { bytes, why: `answer ${i + 1}: ${why}` };
    }
    return { bytes: Buffer.concat(frames.map((frame) => masked(frame))), why: null };
  }
  if (expected?.afterPost) {
    const wrong = checkAnswer("post", /** @type {Case} */ (cases.post), /** @type {Buffer} */ (frames[0]), { kept: true });
    if (wrong) return { bytes, why: `the first answer: ${wrong}` };
  }
  const why = checkAnswer(name, expected, /** @type {Buffer} */ (frames[count - 1]), { saved: !live });
  return { why, bytes: why ? bytes : Buffer.concat([...(interim ? [interim] : []), ...frames.map((frame) => masked(frame, name.startsWith("static-")))]) };
}

/**
 * An answer with what differs between two starts of one build replaced: the date, and a tag made
 * with a key of the process's own. @param {Buffer} answer @param {boolean} [stableTag]
 */
export function masked(answer, stableTag = false) {
  const end = answer.indexOf("\r\n\r\n");
  const head = answer.latin1Slice(0, end).replace(stableTag ? /^(date):[^\r\n]*$/gim : /^(date|etag): .*$/gim, "$1: -");
  return Buffer.concat([Buffer.from(head, "latin1"), answer.subarray(end)]);
}
