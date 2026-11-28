import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmdirSync, rmSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { runInNewContext } from "node:vm";
import { brotliCompressSync, brotliDecompressSync, deflateSync, gzipSync, zstdCompressSync } from "node:zlib";
import { boundedResponseBytes } from "./feature-contract.mjs";
import { sampleBrowserEncoding } from "./qualify.mjs";
import { k6Image, nodeImage } from "./raw-contract.mjs";

const offer = "gzip, deflate, br, zstd";
const locales = ["en-US", "fr-FR", "de-DE"];
const paths = [...locales.map((locale) => `/marketplace/${locale}/item_1`), "/api/marketplace/item_1"];
const accept = (path) => path.startsWith("/api/") ? "application/json" : "text/html";
const canary = "SyntheticPrivateValue8847";
const body = Buffer.from(canary.repeat(100));

async function loopback(t, handler) {
  const server = createServer(handler);
  await new Promise((resolve, reject) => server.once("error", reject).listen(0, "127.0.0.1", resolve));
  t.after(async () => {
    const closed = new Promise((resolve) => server.close(resolve));
    server.closeAllConnections();
    await closed;
  });
  return `http://127.0.0.1:${server.address().port}`;
}

test("explicit samples keep coded entity bytes, not uncompressed bytes, headers, or chunk framing", async (t) => {
  const codings = ["gzip", "deflate", "br", "zstd"];
  const codedBodies = [gzipSync, deflateSync, brotliCompressSync, zstdCompressSync].map((compress) => compress(body));
  const requests = [];
  const base = await loopback(t, (req, res) => {
    requests.push({ method: req.method, path: req.url, headers: req.headers });
    const index = paths.indexOf(req.url);
    const browser = req.headers["accept-encoding"] === offer;
    const bytes = browser ? codedBodies[index] : body;
    res.setHeader("Content-Type", `${accept(req.url)}; charset=utf-8`);
    res.setHeader("ETag", `"${canary}"`);
    res.setHeader("Set-Cookie", `private=${canary}`);
    res.setHeader("X-Private", canary);
    if (browser) res.setHeader("Content-Encoding", codings[index].toUpperCase());
    else if (index === 1) res.setHeader("Content-Encoding", "identity");
    res.setHeader("Transfer-Encoding", "chunked");
    res.write(bytes.subarray(0, 3));
    res.end(bytes.subarray(3));
  });
  const result = await sampleBrowserEncoding({ base });
  assert.deepEqual(result, { schema: "marketplace-encoding-samples/v1", item: "item_1", browserAcceptEncoding: offer,
    samples: [...locales, null].map((locale, i) => ({ target: locale ? "page" : "json", locale,
      identity: { coding: "identity", codedBodyBytes: body.length },
      browser: { coding: codings[i], codedBodyBytes: codedBodies[i].length } })) });
  assert.ok(codedBodies.every((bytes) => bytes.length !== body.length));
  assert.deepEqual(requests, paths.flatMap((path) => ["identity", offer].map((encoding) => ({ method: "GET", path,
    headers: { host: new URL(base).host, connection: "close", accept: accept(path), "accept-encoding": encoding } }))));
  assert.ok(!JSON.stringify(result).includes(canary));
  assert.ok(!JSON.stringify(result).includes(body.toString("base64")));
});

test("a peer that ignores the offer still records a real identity sample", async (t) => {
  const base = await loopback(t, (req, res) => {
    res.writeHead(200, { "Content-Type": accept(req.url) });
    res.end(body);
  });
  const result = await sampleBrowserEncoding({ base: base + "/" });
  assert.equal(result.samples.length, 4);
  for (const row of result.samples) {
    assert.deepEqual(row.identity, { coding: "identity", codedBodyBytes: body.length });
    assert.deepEqual(row.browser, row.identity);
  }
});

test("the sampler observes a coding declaration, not whether its body can be decoded", async (t) => {
  const notBrotli = Buffer.from("this is not Brotli");
  assert.throws(() => brotliDecompressSync(notBrotli));
  const base = await loopback(t, (req, res) => {
    res.setHeader("Content-Type", accept(req.url));
    if (req.headers["accept-encoding"] === offer) res.setHeader("Content-Encoding", "br");
    res.end(notBrotli);
  });
  for (const row of (await sampleBrowserEncoding({ base })).samples)
    assert.deepEqual(row.browser, { coding: "br", codedBodyBytes: notBrotli.length });
});

test("sampling rejects bad responses without copying raw headers, bodies, locations or causes", async (t) => {
  const raw = (req, headers, chunk) => req.socket.end(`HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n${headers}\r\n\r\n${chunk}`);
  for (const [name, variant, reason, reply] of [
    ["unknown coding", "browser", "unsupported content coding", (_req, res) => res.setHeader("Content-Encoding", canary)],
    ["stacked coding", "browser", "unsupported content coding", (_req, res) => res.setHeader("Content-Encoding", ["gzip", "br"])],
    ["unsolicited coding", "identity", "unsupported content coding", (_req, res) => res.setHeader("Content-Encoding", "gzip")],
    ["transfer coding", "browser", "unsupported transfer coding", (req) => raw(req, "Transfer-Encoding: gzip, chunked", "1\r\nx\r\n0\r\n\r\n")],
    ["wrong media type", "browser", "unexpected media type", (_req, res) => res.setHeader("Content-Type", `text/${canary}; type=text/html`)],
    ["redirect", "browser", "expected HTTP 200", (_req, res) => res.writeHead(302, { Location: `/${canary}` })],
    ["failure status", "browser", "expected HTTP 200", (_req, res) => { res.statusCode = 503; }],
    ["incomplete chunk", "browser", "incomplete response or HTTP transport failure", (req) => raw(req, "Transfer-Encoding: chunked", `ffff\r\n${canary}`)],
    ["byte cap", "browser", "body exceeds the byte cap", (_req, res) => res.end(Buffer.alloc(boundedResponseBytes + 1))],
    ["deadline", "browser", "request exceeded its deadline", () => {}],
  ]) await t.test(name, { timeout: 8000 }, async (t) => {
    const requests = [];
    const base = await loopback(t, (req, res) => {
      requests.push(req.url);
      res.setHeader("Content-Type", "text/html");
      res.setHeader("X-Private", canary);
      if (variant === "browser" && req.headers["accept-encoding"] === "identity") { res.end(body); return; }
      reply(req, res);
      if (!["transfer coding", "incomplete chunk", "byte cap", "deadline"].includes(name)) res.end(body);
    });
    await assert.rejects(sampleBrowserEncoding({ base }), (error) => {
      assert.equal(error.name, "Error");
      assert.equal(error.message, `Marketplace encoding sample (en-US, ${variant}): ${reason}`);
      assert.equal(error.cause, undefined);
      return true;
    });
    assert.deepEqual(requests, Array(variant === "identity" ? 1 : 2).fill(paths[0]));
  });
  for (const base of [`http://user:${canary}@127.0.0.1`, `http://127.0.0.1?key=${canary}`, `http://127.0.0.1/${canary}`, `https://127.0.0.1`, canary]) {
    await assert.rejects(sampleBrowserEncoding({ base }), { message: "Marketplace encoding sampling requires a plain HTTP origin" });
  }
});

// Exercise both shipped scripts, substituting only k6's imports and controlling Math.random.
function producer(file, env) {
  const source = readFileSync(new URL(file, import.meta.url), "utf8").replace(/^import .* from "k6(?:\/[^"\n]+)?";\r?$/gm, "")
    .replace(/export (const options|function handleSummary)/g, "$1").replace("export default function ()", "function iteration()");
  const scenario = {}, events = [], statuses = [], counters = [];
  let response, random;
  const api = runInNewContext(`${source}\n({options, handleSummary, iteration});`, {
    __ENV: { BASE: "http://fixture", RATE: "150", DURATION: "15s", VUS: "64", ...env },
    exec: { scenario }, Math: Object.assign(Object.create(Math), { random: () => random }),
    http: { expectedStatuses: (...args) => args, setResponseCallback: (args) => statuses.push(args),
      get(url, options) { events.push(["GET", url, JSON.parse(JSON.stringify(options))]); return response; } },
    check(value, checks) { events.push(["check", Object.fromEntries(Object.entries(checks).map(([key, fn]) => [key, fn(value)]))]); },
    Counter: class {
      constructor(name) { this.name = name; counters.push(name); }
      add(value) { events.push([this.name, value]); }
    },
  });
  return { ...api, counters, statuses, run(iteration, chosenRandom, reply) {
    scenario.iterationInTest = iteration; random = chosenRandom; response = reply; api.iteration(); return events.splice(0);
  } };
}

test("browser producer keeps the identity schedule, work, checks and clock and adds only fixed 200 counters", () => {
  const categories = ["identity", "gzip", "deflate", "br", "zstd", "unsupported"];
  const codingCounters = categories.map((coding) => `marketplace_coding_${coding}`);
  for (const MODE of ["fixed", "closed"]) for (const TARGET of ["page", "json"]) {
    const env = { MODE, TARGET, ...(TARGET === "page" ? { LOCALE: "rotating" } : {}) };
    const old = producer("./load.js", env), browser = producer("./load-browser.js", env);
    assert.equal(JSON.stringify(browser.options), JSON.stringify(old.options));
    assert.deepEqual(browser.statuses, [[200]]);
    assert.deepEqual(browser.statuses, old.statuses);
    assert.deepEqual(browser.counters, [...old.counters, ...codingCounters]);
    assert.equal(JSON.stringify(browser.handleSummary({ state: { testRunDurationMs: 15000.5 } })),
      JSON.stringify(old.handleSummary({ state: { testRunDurationMs: 15000.5 } })));
    const cases = [[200, undefined, "identity"], [200, "identity", "identity"], [200, "GZip", "gzip"], [200, "deflate", "deflate"],
      [200, "br", "br"], [200, "zstd", "zstd"], [200, "br, gzip", "unsupported"], [200, canary, "unsupported"], [200, "", "unsupported"],
      [302, "br"], [503, "gzip"], [0, undefined]];
    cases.forEach(([status, coding, expected], i) => {
      const type = i === 2 ? "text/plain" : TARGET === "page" ? "text/html" : "application/json";
      const reply = { status, headers: { "Content-Type": type, ...(coding === undefined ? {} : { "Content-Encoding": coding }) } };
      const random = [0, 0.5, 0.999][i % 3], legacyEvents = old.run(i, random, reply);
      const events = browser.run(i, random, reply);
      const get = TARGET === "page" ? 1 : 0;
      const id = [1, 126, 500][i % 3];
      assert.deepEqual(legacyEvents[get], ["GET", `http://fixture${TARGET === "page" ? `/marketplace/${locales[i % 3]}` : "/api/marketplace"}/item_${id}`,
        { headers: { "Accept-Encoding": "identity", Accept: TARGET === "page" ? "text/html" : "application/json" }, redirects: 0,
          timeout: "10s", tags: { name: TARGET === "page" ? "/marketplace/:id" : "/api/marketplace/:id" } }]);
      assert.deepEqual(legacyEvents[get + 1], ["check", { "marketplace status 200": status === 200, "marketplace content type": i !== 2 }]);
      legacyEvents[get][2].headers["Accept-Encoding"] = offer;
      const checks = legacyEvents.pop();
      assert.deepEqual(events, [...legacyEvents, ...(expected === undefined ? [] : [[`marketplace_coding_${expected}`, 1]]), checks]);
    });
  }
  for (const env of [{ TARGET: "page" }, { TARGET: "page", LOCALE: "en-US" }, { TARGET: "json", LOCALE: "rotating" }])
    assert.throws(() => producer("./load-browser.js", { MODE: "fixed", ...env }), /locale/i);
});

// No external network, no pulls, one VU and one two-second loopback fixture phase.
test("pinned k6 counts declared HTTP codings without counting a failed compressed reply", { skip: process.env.MARKETPLACE_BROWSER_ENCODING_K6 !== "1" }, (t) => {
  const folder = mkdtempSync(join(tmpdir(), "marketplace-browser-k6-")), ids = [];
  const path = join(folder, "summary.json");
  const docker = (...args) => execFileSync("docker", args, { encoding: "utf8", timeout: 25000, maxBuffer: 2 ** 20, windowsHide: true }).trim();
  t.after(() => {
    try {
      const errors = [];
      for (const id of ids.reverse()) try { docker("rm", "-f", "-v", id); } catch (error) { errors.push(error); }
      assert.equal(errors.length, 0, "fixture container cleanup failed");
    } finally { rmSync(path, { force: true }); rmdirSync(folder); }
  });
  const create = (...args) => {
    const id = docker("create", "--pull=never", "--platform=linux/amd64", "--label", "run.corten.marketplace.fixture=browser-encoding", ...args);
    ids.push(id); return id;
  };
  const serve = `const gzip=require('node:zlib'); let count=0;
    const codings=['identity','gzip','deflate','br','zstd'], encoders=[null,gzip.gzipSync,gzip.deflateSync,gzip.brotliCompressSync,gzip.zstdCompressSync];
    require('node:http').createServer((req,res)=>{
      if(req.url==='/ready')return res.end('ready');
      if(req.method!=='GET'||!/^\\/marketplace\\/(en-US|fr-FR|de-DE)\\/item_[1-9][0-9]*$/.test(req.url)||
        req.headers.accept!=='text/html'||req.headers['accept-encoding']!==${JSON.stringify(offer)}||
        ['if-none-match','if-match','if-modified-since','if-unmodified-since','if-range','cookie','authorization'].some(h=>h in req.headers)){
        res.statusCode=400;return res.end('contract');}
      const slot=count++%6, which=slot===5?1:slot, plain=Buffer.from('<html>fixture</html>');
      res.setHeader('Content-Type','text/html');
      if(which)res.setHeader('Content-Encoding',codings[which]);
      if(slot===5)res.statusCode=503;
      const bytes=which?encoders[which](plain):plain;
      setTimeout(()=>res.end(bytes),45);
    }).listen(8080,'127.0.0.1')`;
  const mock = create("--network=none", "--cpus=1", "--memory=128m", nodeImage, "node", "-e", serve);
  docker("start", mock);
  docker("exec", mock, "node", "-e", `const ready=async()=>{for(let i=0;i<30;i++){
    try {const r=await fetch('http://127.0.0.1:8080/ready',{signal:AbortSignal.timeout(250)});if(r.ok)return;}catch{}
    await new Promise(r=>setTimeout(r,50));}throw Error('fixture did not listen');};ready();`);
  const load = create("--network", `container:${mock}`, "--cpus=1", "--memory=256m",
    "--mount", `type=bind,source=${dirname(fileURLToPath(import.meta.url))},target=/marketplace,readonly`,
    "-e", "MODE=closed", "-e", "VUS=1", "-e", "DURATION=2s", "-e", "TARGET=page", "-e", "LOCALE=rotating", "-e", "BASE=http://127.0.0.1:8080",
    k6Image, "run", "--quiet", "--summary-export", "/tmp/marketplace-summary.json", "/marketplace/load-browser.js");
  docker("start", "-a", load);
  docker("cp", `${load}:/tmp/marketplace-summary.json`, path);
  const { metrics } = JSON.parse(readFileSync(path, "utf8"));
  const requests = metrics.http_reqs.count;
  assert.ok(requests >= 6 && requests <= 50, `fixture made ${requests} requests`);
  assert.equal(metrics.checks.fails, Math.floor(requests / 6));
  assert.equal(metrics.http_req_failed.passes, Math.floor(requests / 6));
  for (const [i, coding] of ["identity", "gzip", "deflate", "br", "zstd"].entries())
    assert.equal(metrics[`marketplace_coding_${coding}`]?.count, Math.floor((requests + 5 - i) / 6), coding);
  assert.equal(metrics.marketplace_coding_unsupported?.count ?? 0, 0);
  t.diagnostic(`${requests} requests, ${metrics.http_req_failed.passes} failed, five declared coding categories on 200s`);
});
