import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { once } from "node:events";
import { request } from "node:http";
import { test } from "node:test";
import { allApps } from "./apps.mjs";
import { edgeCores, edgeOffset, nginxConf } from "./edge.mjs";
import { productionServer } from "./apps/nextjs/server-profile.mjs";

const apps = /** @type {[string, { port: number }][]} */ ([["corten", { port: 18410 }], ["axum-maud", { port: 18427 }]]);

test("one server an app at its edge port, over TLS and HTTP/2, proxied to the app as k6 reaches it directly", () => {
  const text = nginxConf(apps, 4);
  for (const [name, app] of apps) {
    assert.ok(text.includes(`    listen ${app.port + edgeOffset} ssl reuseport;\n    http2 on;`), name);
    assert.ok(text.includes(`  upstream ${name} { zone ${name} 64k; server fsw-${name}:8080 resolve; keepalive 1024; keepalive_requests 1000000; keepalive_timeout 25s; }`), name);
    assert.ok(text.includes(`      proxy_pass http://${name};`), name);
    assert.ok(text.includes(`      proxy_set_header Host fsw-${name}:8080;`), `${name} sees the Host it is listed under`);
  }
  // Kept connections need HTTP/1.1 and no Connection: close (docs/guide/deploy.md#nginx).
  assert.equal(text.match(/proxy_http_version 1\.1;\n      proxy_set_header Connection "";/g)?.length, apps.length);
});

test("a worker a core, no access log, compression, cache or HTTP/3 of its own", () => {
  const text = nginxConf(apps, 4);
  assert.match(text, /^worker_processes 4;$/m);
  assert.match(text, /^  access_log off;$/m);
  assert.match(text, /^  keepalive_requests 1000000;$/m, "k6's connections are kept for the whole phase");
  assert.match(text, /^  resolver 127\.0\.0\.11 valid=1s ipv6=off;$/m, "an app started after the edge is found");
  assert.doesNotMatch(text, /gzip|proxy_cache|quic|http3/);
});

test("the edge's cores are counted from BENCH_EDGE_CPUS", () => {
  assert.equal(edgeCores("4-7"), 4);
  assert.equal(edgeCores("4,6"), 2);
  assert.equal(edgeCores("4-5,8"), 3);
  assert.equal(edgeCores(""), 4, "off a bench host, four CPUs' time");
});

test("Next.js's matched build allows the origin a browser posts its server action from through the edge", () => {
  // Next.js fixes serverActions.allowedOrigins when it builds, so its Dockerfile names the edge's host
  // and passes it to the build, whose config lists it only under the profile.
  const dockerfile = readFileSync(new URL("apps/nextjs/Dockerfile", import.meta.url), "utf8");
  const host = `localhost:${allApps.nextjs.port + edgeOffset}`;
  assert.equal(/^ARG EDGE_HOST=(\S+)$/m.exec(dockerfile)?.[1], host);
  // A build argument is in the environment of the RUN lines after it, so the build reads both.
  assert.match(dockerfile, /^ARG PROFILE=\nARG EDGE_HOST=\S+\nRUN npm run build$/m);
  const config = (/** @type {Record<string, string>} */ env) => {
    const r = spawnSync(process.execPath, ["--input-type=module", "-e", 'const c = (await import("./apps/nextjs/next.config.mjs")).default; console.log(JSON.stringify({ origins: c.experimental?.serverActions?.allowedOrigins ?? null, proxy: c.pageExtensions ?? null }))'], { cwd: import.meta.dirname, encoding: "utf8", env: { PATH: process.env.PATH ?? "", ...env } });
    assert.equal(r.status, 0, r.stderr);
    return JSON.parse(r.stdout);
  };
  const matched = config({ PROFILE: "matched", EDGE_HOST: host });
  assert.deepEqual(matched.origins, [host]);
  assert.ok(matched.proxy.includes("matched.ts"), "the matched build takes proxy.matched.ts");
  assert.deepEqual(config({ PROFILE: "", EDGE_HOST: host }), { origins: null, proxy: null }, "the defaults build's config is as before");
});

for (const PROFILE of ["", "matched"]) {
  test(`Next custom server sends actual ${PROFILE || "default"} HTTP headers and CSP`, async () => {
    const server = productionServer((req, res) => res.end(JSON.stringify({ nonce: req.headers["x-nonce"] ?? null, policy: req.headers["content-security-policy"] ?? null })), { PROFILE });
    await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
    try {
      const get = () => new Promise((resolve, reject) => {
        const req = request({ host: "127.0.0.1", port: server.address().port, path: "/marketplace/en-US/item_1", agent: false }, (res) => {
          let body = "";
          res.setEncoding("utf8").on("data", (part) => body += part);
          res.on("end", () => resolve({ status: res.statusCode, headers: res.headers, body: JSON.parse(body) }));
          res.on("error", reject);
        });
        req.on("error", reject);
        req.setTimeout(2000, () => req.destroy(new Error("header test timed out")));
        req.end();
      });
      const first = await get(), second = await get();
      assert.equal(first.status, 200);
      const expected = { "x-content-type-options": "nosniff", "referrer-policy": "strict-origin-when-cross-origin", "x-frame-options": "DENY", "cross-origin-opener-policy": "same-origin", "permissions-policy": "accelerometer=(), camera=(), geolocation=(), gyroscope=(), magnetometer=(), microphone=(), payment=(), usb=()", "cache-control": "private, no-store" };
      for (const [key, value] of Object.entries(expected)) assert.equal(first.headers[key], PROFILE ? value : undefined, key);
      if (PROFILE) {
        assert.match(first.body.nonce, /^[A-Za-z0-9+/]{22}==$/);
        assert.notEqual(first.body.nonce, second.body.nonce);
        const policy = `default-src 'self'; script-src 'self' 'nonce-${first.body.nonce}'; style-src 'self' 'nonce-${first.body.nonce}'; img-src 'self' data: https:; object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'`;
        assert.equal(first.headers["content-security-policy"], policy);
        assert.equal(first.body.policy, policy, "native handler receives the same trusted nonce policy");
      } else {
        assert.equal(first.headers["content-security-policy"], undefined);
        assert.deepEqual(first.body, { nonce: null, policy: null });
      }
    } finally {
      const closed = once(server, "close");
      server.close(); server.closeAllConnections(); await closed;
    }
  });
}

/** apps.mjs's exports under an environment, from a fresh process. @param {Record<string, string>} env */
const appsUnder = (env) => {
  const r = spawnSync(process.execPath, ["--input-type=module", "-e", 'const a = await import("./apps.mjs"); console.log(JSON.stringify({ apps: Object.keys(a.apps), pageApps: Object.keys(a.pageApps), tierApps: Object.keys(a.tierApps), tierEnv: a.tierEnv, run: a.runArgs("corten", a.allApps.corten, "api", "/f") }))'], { cwd: import.meta.dirname, encoding: "utf8", env: { ...Object.fromEntries(Object.entries(process.env).filter(([k]) => k !== "BENCH_TIER" && k !== "BENCH_APPS")), ...env } });
  return { status: r.status, stderr: r.stderr, ...(r.status === 0 ? JSON.parse(r.stdout) : {}) };
};

test("BENCH_APPS keeps catalog order and excludes JSON-only apps from the page list", () => {
  const picked = appsUnder({ BENCH_APPS: "aspnet-aot, corten,aspnet" });
  assert.equal(picked.status, 0, picked.stderr);
  assert.deepEqual(picked.apps, ["corten", "aspnet", "aspnet-aot"]);
  assert.deepEqual(picked.pageApps, ["corten", "aspnet"]);
  assert.match(appsUnder({ BENCH_APPS: "aspnet" }).stderr, /must include corten/);
  assert.match(appsUnder({ BENCH_APPS: "corten,nope" }).stderr, /names nope, which is not an app/);
});

test("the matched tier starts its apps with the profile and only its apps; the defaults tier is as before", () => {
  const defaults = appsUnder({});
  assert.equal(defaults.status, 0, defaults.stderr);
  assert.deepEqual(defaults.tierEnv, []);
  assert.ok(!defaults.run.some((/** @type {string} */ a) => /^(PROFILE|MAX_CONNECTIONS)=/.test(a)), "no profile in the defaults tier");
  assert.equal(defaults.apps.length, Object.keys(allApps).length);
  const matched = appsUnder({ BENCH_TIER: "matched" });
  assert.equal(matched.status, 0, matched.stderr);
  assert.deepEqual(matched.tierEnv, ["-e", "PROFILE=matched", "-e", "MAX_CONNECTIONS=1000"]);
  const run = matched.run;
  assert.ok(run.indexOf("PROFILE=matched") > 0 && run.indexOf("PROFILE=matched") < run.indexOf("cb-corten"), "set before the image");
  for (const name of ["corten", "axum-maud"]) assert.ok(matched.tierApps.includes(name), name);
  assert.deepEqual(matched.apps, matched.tierApps);
  assert.ok(matched.tierApps.every((/** @type {string} */ n) => /** @type {{ matched?: boolean }} */ (allApps[/** @type {keyof typeof allApps} */ (n)]).matched), "only the tier's apps");
  assert.deepEqual(appsUnder({ BENCH_TIER: "matched", BENCH_APPS: "axum-maud,corten" }).apps, ["corten", "axum-maud"]);
  assert.match(appsUnder({ BENCH_TIER: "matched", BENCH_APPS: "corten,gin" }).stderr, /names gin, which is not in the matched tier/);
  assert.match(appsUnder({ BENCH_TIER: "fast" }).stderr, /BENCH_TIER is defaults or matched/);
});

test("an app whose config is fixed at build runs its own image in the matched tier, built with the profile", async () => {
  const under = (/** @type {Record<string, string>} */ env) => {
    const r = spawnSync(process.execPath, ["--input-type=module", "-e", 'const a = await import("./apps.mjs"); console.log(JSON.stringify({ image: a.tierApps.nextjs.image, run: a.runArgs("nextjs", a.tierApps.nextjs, "api", "/f").at(-1), build: a.buildArgs("nextjs", a.tier), other: a.buildArgs("axum-maud", a.tier) }))'], { cwd: import.meta.dirname, encoding: "utf8", env: { ...Object.fromEntries(Object.entries(process.env).filter(([k]) => k !== "BENCH_TIER" && k !== "BENCH_APPS")), ...env } });
    assert.equal(r.status, 0, r.stderr);
    return JSON.parse(r.stdout);
  };
  const defaults = under({});
  assert.equal(defaults.image, "cb-nextjs");
  assert.deepEqual(defaults.build, ["build", "-q", "-t", "cb-nextjs", "bench/fullstack/apps/nextjs"]);
  const matched = under({ BENCH_TIER: "matched" });
  assert.equal(matched.image, "cb-nextjs-matched");
  assert.equal(matched.run, "cb-nextjs-matched");
  assert.deepEqual(matched.build, ["build", "-q", "--build-arg", "PROFILE=matched", "-t", "cb-nextjs-matched", "bench/fullstack/apps/nextjs"]);
  assert.deepEqual(matched.other, ["build", "-q", "-t", "cb-axum-maud", "bench/fullstack/apps/axum-maud"], "an app without a matched image builds as before");
  const corten = spawnSync(process.execPath, ["--input-type=module", "-e", 'const a = await import("./apps.mjs"); a.buildArgs("corten", "matched")'], { cwd: import.meta.dirname, encoding: "utf8" });
  assert.match(corten.stderr, /examples\/card-market's, not built by buildArgs/);
});
