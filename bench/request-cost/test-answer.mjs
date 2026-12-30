import zlib from "node:zlib";
import { casesFor, CONTINUE, OFFER_REPLIES, PROSE_MAIN } from "./requests.mjs";

const page = "<!DOCTYPE html><table><tr><td>119</td><td>A row of the page, about as long as a row of a listing is</td><td>833</td></tr></table></main></body></html>";
const layoutPage = `<!DOCTYPE html><html lang="en"><head><meta name="corten-callers" content="${"0".repeat(16)}"></head><body><header>Count 7</header><main>${PROSE_MAIN}</main></body></html>`;
const errorPage = "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>Error</title></head><body><main><p>error</p></main></body></html>";

const prefills = {
  "prefill-f32": '<input type="number" name="gauge" value="335545.10" min="0" max="1000000" step="0.05">',
  "prefill-f32-exact": '<input type="number" name="gauge" value="335545.25" min="0" max="1000000" step="0.05">',
  "prefill-f64": '<input type="number" name="amount" value="0.35" min="0.35" max="10" step="1">',
};

/** The answer a case must get, as `count.mjs --answers` writes it. @param {string} name */
export function answer(name, native = false) {
  const { body, encoding, keep10, turnover, quiet, replyAfterFin, discardUpload, bodyReset, stalledOffer, type, status, cache, allow, afterPost, setCookie, cookies, location, hsts } = casesFor(native)[name];
  if (turnover === "no-answer") return Buffer.alloc(0);
  if (turnover === "switch") return Buffer.from("HTTP/1.1 101 Switching Protocols\r\nconnection: upgrade\r\nupgrade: websocket\r\nsec-websocket-accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\ndate: -\r\n\r\n\x88\x00", "latin1");
  if (turnover === "tunnel") return Buffer.from(`HTTP/1.1 200 OK\r\ndate: -\r\n\r\n${body}`);
  if (status === 204) return Buffer.from(`HTTP/1.1 204 No Content\r\nallow: ${allow}\r\ndate: -\r\n\r\n`);
  if (quiet) return Buffer.from(`HTTP/${quiet} 503 Service Unavailable\r\ncontent-length: 0\r\ncache-control: private, no-store\r\n${quiet === "1.1" ? "connection: close\r\n" : ""}date: -\r\n\r\n`);
  if (discardUpload) return Buffer.concat([Buffer.from(CONTINUE), answer("quiet-timeout-own")]);
  if (bodyReset) return Buffer.from(CONTINUE);
  if (stalledOffer) return Buffer.concat(Array.from({ length: OFFER_REPLIES }, (_, i) => {
    const body = String(i + 1);
    return Buffer.from(`HTTP/1.1 200 OK\r\ncontent-length: ${body.length}\r\ncontent-type: ${type}\r\ndate: -\r\n\r\n${body}`);
  }));
  if (name === "idle-feed-own") return Buffer.from("HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ntransfer-encoding: chunked\r\ndate: -\r\n\r\nD\r\nretry: 1000\n\n\r\n");
  if (replyAfterFin) return Buffer.from(`HTTP/1.1 200 OK\r\ncontent-length: ${Buffer.byteLength(String(body))}\r\ncontent-type: ${type}\r\ndate: -\r\n\r\n${body}`);
  const input = prefills[/** @type {keyof typeof prefills} */ (name)];
  const document = name.startsWith("error-page") ? errorPage : name === "patch-cookie" ? '<p id="saved">saved</p>' : name === "page-layout" ? layoutPage : name === "page-prose" ? `<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>Items</title></head><body><main>${PROSE_MAIN}</main></body></html>`
    : input ? `<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>Number field prefill</title></head><body><main><label>Amount${input}</label></main></body></html>` : page;
  const plain = typeof body === "string" ? body : document;
  const sent = encoding === "br" ? zlib.brotliCompressSync(plain) : encoding === "gzip" ? zlib.gzipSync(plain)
    : encoding === "zstd" ? zlib.zstdCompressSync(plain) : Buffer.from(plain);
  const policy = cache !== undefined ? `${type ? `content-type: ${type}\r\n` : ""}cache-control: ${cache}\r\n` : name === "page-public" ? "cache-control: public, max-age=60\r\n" : turnover === "close" ? `${type ? `content-type: ${type}\r\n` : ""}connection: close\r\n` : type ? `content-type: ${type}\r\n` : keep10 ? "connection: keep-alive\r\n" : "";
  const opener = "cross-origin-opener-policy: same-origin\r\n";
  if (status === 304) return Buffer.from(`HTTP/1.1 304 Not Modified\r\netag: ${name.startsWith("static-") ? `${name.includes("zstd") ? "W/" : ""}"0f7aa279888e1555"` : "-"}\r\nvary: accept-encoding\r\ncache-control: no-cache\r\n${opener}date: -\r\n\r\n`);
  if (status === 416) return Buffer.from("HTTP/1.1 416 Range Not Satisfiable\r\ncontent-length: 0\r\ncontent-range: bytes */3520\r\nvary: accept-encoding\r\ncache-control: private, no-cache\r\ndate: -\r\n\r\n");
  const asset = name.startsWith("static-") ? `etag: "0f7aa279888e1555"\r\ncache-control: ${status === 412 ? "private, no-store" : "no-cache"}\r\n${status === 206 ? "content-range: bytes 157-1180/3520\r\n" : ""}vary: accept-encoding\r\n${opener}` : "";
  const fields = asset + (name === "json-compressed-own" ? "vary: accept-encoding\r\n" : "") +
    (setCookie === undefined ? "" : `set-cookie: ${setCookie}\r\n`) +
    (cookies === undefined ? "" : `corten-cookies: ${cookies}\r\n`) +
    (location === undefined ? "" : `location: ${location}\r\n`) +
    (typeof hsts === "string" ? `strict-transport-security: ${hsts}\r\n` : "");
  const reason = status === 206 ? "206 Partial Content" : status === 412 ? "412 Precondition Failed" : status === 301 ? "301 Moved Permanently" : status === 400 ? "400 Bad Request" : status === 403 ? "403 Forbidden" : status === 431 ? "431 Request Header Fields Too Large" : status === 500 ? "500 Internal Server Error"
    : status === 501 ? "501 Not Implemented" : "200 OK";
  const reply = Buffer.concat([Buffer.from(`HTTP/${keep10 ? "1.0" : "1.1"} ${reason}\r\ncontent-length: ${sent.length}\r\n${encoding ? `content-encoding: ${encoding}\r\n` : ""}${policy}${fields}date: -\r\n\r\n`), sent]);
  return afterPost ? Buffer.concat([answer("post"), reply]) : reply;
}
