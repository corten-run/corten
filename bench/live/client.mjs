// The live load test's clients (README.md). Subscribers, split over one thread per load core, each
// connect the way the framework's own browser client does: server-sent events, Corten's feed or
// Phoenix Channels. The main thread publishes numbered messages and reads the app's CPU and memory
// from Docker at the edges of the measured window.
import http from "node:http";
import { fileURLToPath } from "node:url";
import { Worker, isMainThread, parentPort, workerData } from "node:worker_threads";

const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
// One monotonic clock for every thread: performance.now() starts at each thread's own zero.
const now = () => { const [s, ns] = process.hrtime(); return s * 1000 + ns / 1e6; };
const at = (sorted, p) => sorted.length ? sorted[Math.min(sorted.length - 1, Math.floor(p * sorted.length))] : null;
const sum = (rows, key) => rows.reduce((n, row) => n + row[key], 0);
const retryMs = 500;

function sorted(lists) {
  const all = new Float32Array(sum(lists, "length"));
  let next = 0;
  for (const list of lists) { all.set(list, next); next += list.length; }
  return all.sort();
}

/** The app container's CPU time and memory, without the page cache it can give back. */
export const dockerStats = (container) => new Promise((done, fail) => {
  http.get({ socketPath: "/var/run/docker.sock", path: `/containers/${container}/stats?stream=false&one-shot=true` }, (res) => {
    let body = "";
    res.on("data", (chunk) => { body += chunk; }).on("end", () => {
      try {
        const { cpu_stats: cpu, memory_stats: memory } = JSON.parse(body);
        done({ cpuMs: cpu.cpu_usage.total_usage / 1e6, memory: memory.usage - (memory.stats.inactive_file ?? 0) });
      } catch { fail(new Error(`no Docker stats for ${container}: ${body.slice(0, 200)}`)); }
    });
  }).on("error", fail);
});

/**
 * One app, one pass: every level of `clients` in turn on one set of connections, then the
 * reconnect test at the last level.
 */
export async function load({ base, transport, path, clients: levels, rate, warm, seconds, threads, drainMs = 30_000, backMs = 60_000 }, stats) {
  // By a message's number: when it was sent, and when it was due if the one before it held it up.
  const sent = new Float64Array(new SharedArrayBuffer(8 * 100_000)), due = new Float64Array(new SharedArrayBuffer(8 * 100_000));
  const delivered = new Int32Array(new SharedArrayBuffer(4 * threads));
  const published = new Int32Array(new SharedArrayBuffer(4));
  const pool = Array.from({ length: threads }, (_, index) => new Worker(fileURLToPath(import.meta.url),
    { workerData: { live: { base, transport, path, index, sent, due, delivered, published } } }));
  const broken = new Promise((_, fail) => { for (const worker of pool) worker.on("error", fail); });
  broken.catch(() => {});
  const ask = (type, each = () => ({})) => Promise.race([broken, Promise.all(pool.map((worker, i) => new Promise((done) => {
    worker.once("message", done);
    worker.postMessage({ type, ...each(i) });
  })))]);
  const total = () => delivered.reduce((n, count) => n + count, 0);
  const agent = new http.Agent({ keepAlive: true });
  let publishErrors = 0;
  // One at a time, so the order is the server's doing. One the server holds up counts its wait.
  const publish = async (ms, going = () => true) => {
    const begin = now();
    for (let i = 0; (i * 1000) / rate < ms && now() - begin < ms && going(); i += 1) {
      const planned = begin + (i * 1000) / rate, wait = planned - now();
      if (wait > 0) await sleep(wait);
      const seq = published[0] + 1, body = JSON.stringify({ seq, sent: Date.now(), price: "$12.34" });
      sent[seq] = now();
      due[seq] = wait > 0 ? sent[seq] : planned;
      published[0] = seq;
      await new Promise((done) => {
        const failed = () => { publishErrors += 1; done(); };
        const req = http.request(new URL("/live/publish", base), { method: "POST", agent, timeout: 10_000,
          headers: { "content-type": "application/json", "content-length": Buffer.byteLength(body) } }, (res) => {
          res.resume().on("end", () => res.statusCode < 300 ? done() : failed());
        });
        req.on("timeout", () => req.destroy(new Error("timeout"))).on("error", failed).end(body);
      });
    }
    if (going()) await sleep(Math.max(0, begin + ms - now()));
  };
  // Until nothing has arrived for a second.
  const drain = async () => {
    const until = now() + drainMs;
    for (let before = -1; before !== total() && now() < until;) { before = total(); await sleep(1000); }
  };
  try {
    const result = { idleMemory: (await stats()).memory, levels: [] };
    let open = 0;
    for (const clients of levels) {
      const share = (i) => Math.floor((clients - open) / threads) + (i < (clients - open) % threads ? 1 : 0);
      const opened = await ask("open", (i) => ({ count: share(i), perSecond: 1000 / threads }));
      open = clients;
      if (sum(opened, "connected") < clients) throw new Error(`${sum(opened, "connected")} of ${clients} clients connected`);
      await publish(warm * 1000);
      const from = published[0];
      publishErrors = 0;
      await ask("measure", () => ({ from }));
      const busy = pool.map((worker) => worker.performance.eventLoopUtilization());
      const first = await stats(), before = total(), begin = now();
      await publish(seconds * 1000);
      const last = await stats(), after = total(), end = now();
      const clientThreadBusy = Math.max(...pool.map((worker, i) => worker.performance.eventLoopUtilization(busy[i]).utilization));
      await drain();
      const reports = await ask("report"), delays = sorted(reports.map((r) => r.delays));
      result.levels.push({
        clients, published: published[0] - from, publishErrors,
        deliveredPerSecond: (after - before) / ((end - begin) / 1000),
        delayMs: { p50: at(delays, 0.5), p99: at(delays, 0.99) },
        cpuPercent: (last.cpuMs - first.cpuMs) / (end - begin) * 100,
        cpuUsPerDelivery: (last.cpuMs - first.cpuMs) * 1000 / (after - before),
        memory: last.memory,
        missed: sum(reports, "missed"), repeated: sum(reports, "repeated"), dropped: sum(reports, "dropped"), clientThreadBusy,
      });
    }
    // Every client goes at once while messages keep coming. One is back when it gets a message
    // published after it went.
    await ask("measure", () => ({ from: published[0] }));
    let going = true;
    const publishing = publish(Infinity, () => going);
    await sleep(1000);
    const back = sorted((await ask("reconnect", () => ({ backMs }))).map((r) => r.back));
    going = false;
    await publishing;
    await drain();
    result.reconnect = { clients: open, back: back.length, halfMs: back[Math.ceil(open / 2) - 1] ?? null,
      allMs: back.length === open ? back.at(-1) : null, missed: sum(await ask("report"), "missed") };
    return result;
  } finally {
    agent.destroy();
    await Promise.all(pool.map((worker) => worker.terminate()));
  }
}

function subscribers({ base, transport, path, index, sent, due, delivered, published }) {
  const { hostname, port, host } = new URL(base);
  const clients = [];
  let from = 0, delays = [], repeated = 0, dropped = 0, wentAt = Infinity, back = [];
  const received = (c, text) => {
    const field = text.lastIndexOf('"seq":'); // the last: Corten's patch has the feed's own first
    if (field < 0) return;
    const seq = parseInt(text.slice(field + 6, field + 16), 10), time = now();
    if (seq <= c.last) { repeated += 1; return; }
    delivered[index] += 1;
    c.missed += seq - c.last - 1;
    c.last = seq;
    if (seq > from) delays.push(time - due[seq]);
    if (!c.back && sent[seq] > wentAt) { c.back = true; back.push(time - wentAt); }
  };
  const lost = (c, connection) => {
    if (c.connection !== connection) return; // one we closed or replaced
    if (c.open) dropped += 1;
    c.open = false;
    c.connection = null;
    setTimeout(() => { if (!c.connection) connect(c); }, retryMs);
  };
  const get = (c, url, onResponse) => {
    const req = http.get({ hostname, port, path: url, agent: false, headers: { accept: "text/event-stream" } }, (res) => {
      if (res.statusCode === 200) onResponse(res.setEncoding("utf8")); else req.destroy();
    });
    c.connection = req;
    c.close = () => req.destroy();
    req.on("error", () => {}).on("close", () => lost(c, req));
  };
  const events = (c, url, onEvent) => get(c, url, (res) => {
    let rest = "";
    c.open = true;
    res.on("data", (chunk) => {
      const text = rest + chunk;
      let start = 0;
      for (let end; (end = text.indexOf("\n\n", start)) >= 0; start = end + 2) onEvent(text.slice(start, end));
      rest = text.slice(start);
    });
  });
  const connect = {
    sse: (c) => events(c, path, (text) => received(c, text)),
    // As subscribe() in corten.js: the snapshot, then the stream from its cursor, which a
    // reconnect resumes. A `sync` event says the cursor is too old, so start again.
    feed(c) {
      const follow = () => events(c, `${path}/live?since=${encodeURIComponent(c.cursor)}`, (text) => {
        if (text.startsWith("event: sync")) { c.cursor = null; c.close(); return; }
        const id = text.indexOf("\nid: ");
        if (id >= 0) c.cursor = text.slice(id + 5, text.indexOf("\n", id + 5));
        received(c, text);
      });
      if (c.cursor) return follow();
      get(c, path, (res) => {
        let body = "";
        res.on("data", (chunk) => { body += chunk; }).on("end", () => {
          const { epoch, seq } = JSON.parse(body);
          c.cursor = `${epoch}-${seq}`;
          follow();
        });
      });
    },
    phoenix(c) {
      const ws = new WebSocket(`ws://${host}${path}`, { headers: { origin: "http://localhost" } });
      let beat;
      c.connection = ws;
      c.close = () => { clearInterval(beat); ws.close(); };
      ws.onopen = () => {
        ws.send('["1","1","prices","phx_join",{}]');
        beat = setInterval(() => ws.send('[null,"beat","phoenix","heartbeat",{}]'), 30_000);
      };
      ws.onmessage = ({ data }) => {
        if (c.connection !== ws) return;
        if (data.startsWith('["1","1",')) c.open = data.includes('"status":"ok"'); else received(c, data);
      };
      ws.onerror = () => {};
      ws.onclose = () => { clearInterval(beat); lost(c, ws); };
    },
  }[transport];
  const settled = async (done, ms) => { for (const until = now() + ms; !done() && now() < until;) await sleep(10); };
  const commands = {
    async open({ count, perSecond }) {
      const begin = now();
      for (let i = 0; i < count; i += 1) {
        const wait = begin + (i * 1000) / perSecond - now();
        if (wait > 5) await sleep(wait);
        const c = { last: published[0], missed: 0, open: false, back: true };
        clients.push(c);
        connect(c);
      }
      await settled(() => clients.every((c) => c.open), 60_000);
      return { connected: clients.filter((c) => c.open).length };
    },
    measure(message) {
      ({ from } = message);
      delays = []; repeated = 0; dropped = 0;
      for (const c of clients) c.missed = 0;
      return {};
    },
    report() {
      const missed = clients.reduce((n, c) => n + c.missed + published[0] - c.last, 0);
      for (const c of clients) c.last = published[0];
      return { delays: Float32Array.from(delays), missed, repeated, dropped };
    },
    async reconnect({ backMs }) {
      back = [];
      wentAt = now();
      for (const c of clients) {
        const { close } = c;
        c.connection = null; c.open = false; c.back = false;
        close();
        connect(c);
      }
      await settled(() => back.length === clients.length, backMs);
      return { back: Float32Array.from(back) };
    },
  };
  parentPort.on("message", async (message) => parentPort.postMessage(await commands[message.type](message)));
}

if (!isMainThread && workerData?.live) subscribers(workerData.live);
else if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const { container, ...settings } = JSON.parse(process.argv[2]);
  console.log(JSON.stringify(await load(settings, () => dockerStats(container))));
}
