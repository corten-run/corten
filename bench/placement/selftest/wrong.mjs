// wrong.mjs <port> [other | same <capture>]: a stand-in that answers every request 200 with a body
// no build of a probe sends, for selftest.sh's case that two binaries answering differently stop
// a placement; with "other", another body of the same length and the same headers; with
// "same", the probe's own body and shell key under otherwise different headers.
// wrong.mjs digest <capture> prints the comparison digest of that same captured reply.
import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import { comparisonBytes, sha256 } from "../answers.mjs";

const [port, mode, file] = process.argv.slice(2);
const headers = { "content-type": "text/html; charset=utf-8" };
let body = mode === "other" ? "<!doctype html><p>NOT THE PROBE</p>" : "<!doctype html><p>not the probe</p>";
if (port === "digest" || mode === "same") {
  const capture = port === "digest" ? mode : file;
  body = readFileSync(`${capture}.body`);
  const compared = comparisonBytes(readFileSync(`${capture}.raw-headers`), body, []);
  if (port === "digest") console.log(sha256(compared.body));
  if (compared.key) headers["corten-shell"] = compared.key;
}
if (port !== "digest") createServer((_, res) => { res.writeHead(200, headers); res.end(body); }).listen(Number(port), "127.0.0.1");
