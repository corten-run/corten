// Checks one app against the reference before it joins a round: starts both with the fixture
// (items in memory, so the home page is Corten's cards, which a round's item-API source never
// shows), compares the app's pages' visible text and outline (parity.mjs) and how they look
// (look.mjs), the JSON route's body with the reference's, and the 404s. The two fsw-* names
// must be free. Build cb-corten from this tree first. The check removes its own containers
// when it ends, failed or not, unless given keep. An app
// that serves only the JSON (`pages: false`) is checked on the JSON of every fixture item instead.
// Usage: node check-app.mjs <app> [reference=corten] [keep]
import { spawnSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { apps, network, readyPath, runArgs } from "./apps.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const [name, reference = "corten", keep] = process.argv.slice(2);
const app = apps[name];
if (!app) throw new Error(`unknown app ${name}`);
const docker = (...args) => spawnSync("docker", args, { encoding: "utf8", timeout: 30_000, killSignal: "SIGKILL" });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
if (!apps[reference]) throw new Error(`unknown reference ${reference}`);
if (keep !== undefined && keep !== "keep") throw new Error(`the third argument is keep, not ${keep}`);
docker("network", "create", network);
const key = "run.corten.fullstack.review", owner = randomUUID();
const label = `${key}=${owner}`;
const created = new Map();
// The guide asks reviewers to post the output; do not copy arbitrary daemon messages into it.
function problem(r) {
  if (r.error?.code === "ENOENT") return "Docker executable not found";
  if (r.error?.code === "ETIMEDOUT") return "Docker command timed out";
  if (/port is already allocated|address already in use/i.test(r.stderr ?? "")) return "host port already in use";
  if (/container name .*already in use/i.test(r.stderr ?? "")) return "container name already in use";
  return r.status === 0 ? "unexpected Docker output" : Number.isInteger(r.status) ? `Docker exit ${r.status}` : "Docker command failed";
}
function owned(id) {
  const inspect = docker("container", "inspect", "--format", `{{.Id}} {{index .Config.Labels "${key}"}}`, id);
  return inspect.status === 0 && inspect.stdout.trim() === `${id} ${owner}`;
}
// Synchronous, so it runs on every way out: the last check, a thrown error, an app that never
// answers, or Ctrl+C (made an exit below, since a signal ends Node without one).
process.on("exit", () => {
  if (keep) {
    if (created.size) console.error(`keep: inspect containers with label ${label}`);
    return;
  }
  for (const [n, id] of created) {
    if (owned(id) && docker("rm", "-f", "-v", id).status === 0) continue;
    console.error(`fsw-${n}: removal not confirmed for ${id}; inspect containers with label ${label}`);
    if (!process.exitCode) process.exitCode = 1;
  }
});
// (A signal waits while parity.mjs or look.mjs runs, which blocks; Ctrl+C reaches them too.)
process.on("SIGINT", () => process.exit(130));
process.on("SIGTERM", () => process.exit(143));
for (const n of new Set([reference, name])) {
  const [command, mode, ...args] = runArgs(n, apps[n], "fixture", join(here, "fixtures"));
  if (command !== "run" || mode !== "-d") throw new Error("expected detached app run arguments");
  const result = docker("create", "--label", label, ...args);
  const id = result.stdout?.trim();
  if (result.status !== 0 || !id || !/^[0-9a-f]{64}$/.test(id))
    throw new Error(`fsw-${n}: create not acknowledged (${problem(result)}); inspect containers with label ${label}`);
  created.set(n, id);
  if (!owned(id)) throw new Error(`fsw-${n}: container ownership not confirmed; start refused`);
  const start = docker("start", id);
  if (start.status !== 0) throw new Error(`fsw-${n}: start not confirmed for ${id} (${problem(start)})`);
}
const base = `http://localhost:${app.port}`;
for (const n of [reference, name]) {
  const started = Date.now();
  let ready = false;
  while (!ready && Date.now() - started < 120_000) {
    try { ready = (await fetch(`http://localhost:${apps[n].port}${readyPath(apps[n])}`)).ok; } catch {}
    if (!ready) await sleep(250);
  }
  if (!ready) {
    const id = created.get(n);
    const hint = keep && owned(id) ? `; inspect privately with docker logs ${id}` : "";
    throw new Error(`${n} did not answer in 120 s${hint}`);
  }
  console.log(`${n} ready after ${Date.now() - started} ms`);
}
const failures = [];
const check = (label, ok, detail = "") => { console.log(`${ok ? "ok  " : "FAIL"} ${label}${detail ? ` (${detail})` : ""}`); if (!ok) failures.push(label); };
// Key order is not part of the JSON's meaning (Elixir maps, for one, do not keep it).
const canonical = (v) => Array.isArray(v) ? v.map(canonical) : v && typeof v === "object" ? Object.fromEntries(Object.keys(v).sort().map((k) => [k, canonical(v[k])])) : v;
const pages = app.pages !== false;
const parity = !pages ? null : spawnSync("node", [join(here, "parity.mjs"), `${reference},${name}`, reference], { encoding: "utf8" });
/** The last lines a child printed, or its error when it printed nothing (it crashed). */
const tail = (/** @type {{ stdout: string, stderr: string }} */ r) => (r.stdout.trim() || r.stderr.trim()).split("\n").slice(-3).join(" | ").slice(0, 900);
if (parity) check("pages have the reference's visible text and outline", parity.status === 0, tail(parity));
const look = !pages ? null : spawnSync("node", [join(here, "look.mjs"), `${reference},${name}`, reference], { encoding: "utf8" });
/** A check's detail, led by how many loads needed a second try: look.mjs's and show-all.mjs's own
 * retries are JSON lines with retry, steady()'s are plain lines starting "retry ". */
const detail = (/** @type {{ stdout: string, stderr: string }} */ r) => {
  const retries = r.stdout.split("\n").filter((l) => /^retry |"retry"/.test(l)).length;
  return [retries ? `${retries} ${retries === 1 ? "load" : "loads"} needed a second try` : "", tail(r)].filter(Boolean).join(" | ");
};
if (look) check("pages look like the reference's", look.status === 0, detail(look));
const showAll = !pages ? null : spawnSync("node", [join(here, "show-all.mjs"), name], { encoding: "utf8" });
if (showAll) check('"Show all" shows every offer, with a script and without', showAll.status === 0, detail(showAll));
const refBase = `http://localhost:${apps[reference].port}`;
/** The requests below that needed a second try, reported with the result. */
let secondTries = 0;
/** Once more on a reset connection alone, as parity.mjs does (Docker Desktop's port proxy drops a
 * kept-alive connection that sat idle while the browser checks ran). */
const fetchAgain = async (/** @type {string} */ url) => {
  try {
    return await globalThis.fetch(url);
  } catch (error) {
    const code = error instanceof Error && error.cause && typeof error.cause === "object" && "code" in error.cause ? error.cause.code : undefined;
    if (code !== "ECONNRESET" && code !== "UND_ERR_SOCKET") throw error;
    console.log(`retry ${url} (${code})`);
    secondTries += 1;
    return globalThis.fetch(url);
  }
};
for (const id of ["item_5", "item_17", "item_12345"]) {
  const [a, b] = await Promise.all([fetchAgain(`${refBase}/api/items/${id}`), fetchAgain(`${base}/api/items/${id}`)]);
  const [ja, jb] = [await a.json(), await b.json()];
  const same = JSON.stringify(canonical(ja)) === JSON.stringify(canonical(jb));
  check(`JSON for ${id} matches`, b.ok && (b.headers.get("content-type") ?? "").includes("application/json") && same, `${b.status} ${b.headers.get("content-type")}, ${(await (await fetchAgain(`${base}/api/items/${id}`)).arrayBuffer()).byteLength} bytes`);
}
if (!pages) {
  // Every fixture item, since the JSON is all such an app serves.
  const ids = Object.keys(JSON.parse(readFileSync(join(here, "fixtures", "items.json"), "utf8")));
  // Byte for byte, so escaping and number formatting count, except that .NET writes a whole
  // number in a double as 9 where Corten writes 9.0 (the same value).
  const whole = (/** @type {string} */ text) => text.replace(/("price_value":-?\d+)\.0([,}])/g, "$1$2");
  const differ = [];
  for (const id of ids) {
    const [a, b] = await Promise.all([fetchAgain(`${refBase}/api/items/${id}`), fetchAgain(`${base}/api/items/${id}`)]);
    if (a.status !== b.status || whole(await a.text()) !== await b.text()) differ.push(id);
  }
  check(`JSON for all ${ids.length} fixture items has the reference's bytes (whole numbers aside)`, differ.length === 0, differ.slice(0, 5).join(", "));
  const missing = await fetchAgain(`${base}/api/items/does-not-exist`);
  check("unknown item JSON is a problem+json 404", missing.status === 404 && (missing.headers.get("content-type") ?? "").startsWith("application/problem+json"));
} else {
  check("unknown item page is 404", (await fetchAgain(`${base}/items/does-not-exist`)).status === 404);
  check("unknown item JSON is 404", (await fetchAgain(`${base}/api/items/does-not-exist`)).status === 404);
  check("home page links item_5", (await (await fetchAgain(`${base}/`)).text()).includes('href="/items/item_5"'));
}
const again = secondTries ? ` (${secondTries} ${secondTries === 1 ? "request" : "requests"} needed a second try)` : "";
console.log(`${failures.length ? `${failures.length} failed` : "parity checks passed"}${again}`);
process.exit(failures.length ? 1 : 0);
