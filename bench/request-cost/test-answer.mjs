import zlib from "node:zlib";
import { cases } from "./requests.mjs";

const page = "<!DOCTYPE html><table><tr><td>119</td><td>A row of the page, about as long as a row of a listing is</td><td>833</td></tr></table></main></body></html>";

/** The answer a case must get, as `count.mjs --answers` writes it. @param {string} name */
export function answer(name) {
  const { body, encoding, keep10, turnover } = /** @type {typeof cases[string]} */ (cases[name]);
  if (turnover === "switch") return Buffer.from("HTTP/1.1 101 Switching Protocols\r\nconnection: upgrade\r\nupgrade: websocket\r\nsec-websocket-accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\ndate: -\r\n\r\n\x88\x00", "latin1");
  const sent = typeof body === "string" ? Buffer.from(body) : encoding ? zlib.zstdCompressSync(page) : Buffer.from(page);
  const policy = name === "page-public" ? "cache-control: public, max-age=60\r\n" : name === "screen-json" ? "content-type: application/json\r\n" : turnover === "close" ? "connection: close\r\n" : keep10 ? "connection: keep-alive\r\n" : "";
  return Buffer.concat([Buffer.from(`HTTP/${keep10 ? "1.0" : "1.1"} 200 OK\r\ncontent-length: ${sent.length}\r\n${encoding ? `content-encoding: ${encoding}\r\n` : ""}${policy}date: -\r\n\r\n`), sent]);
}
