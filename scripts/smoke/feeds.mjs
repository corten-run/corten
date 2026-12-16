import http from "node:http";
import { once } from "node:events";
import { setTimeout as delay } from "node:timers/promises";
import { errors as playwrightErrors } from "@playwright/test";
import { base, engine, skip, check, cleanUp, driverStep, deliverFixture, watchRoute, withCleanup } from "./helpers.mjs";

/** @param {string} name @param {Promise<unknown>} wait @param {number} timeout */
export const observe = (name, wait, timeout) => driverStep(name, wait.then(() => true, (cause) => {
  if (cause instanceof playwrightErrors.TimeoutError) return false;
  throw new Error(`${name} failed`, { cause });
}), timeout + 1000);

/** @param {import("node:http").Server} server */
export function closeResetServer(server) {
  const closed = new Promise((resolve, reject) =>
    server.close((error) => error && error.code !== "ERR_SERVER_NOT_RUNNING" ? reject(error) : resolve(undefined)));
  server.closeAllConnections();
  return driverStep("feed reset: close the live server", closed);
}

/** @param {string} name @param {boolean} passed @param {string} detail @param {...(string | false)} missedPolls */
export function checkFeedOutcome(name, passed, detail, ...missedPolls) {
  check(name, passed, [...missedPolls.filter(Boolean), detail].join(", "));
}

export function recordRetryFetch() {
  const w = /** @type {any} */ (window);
  const probe = (w.__retriedFetchProbe ??= {});
  if (probe.closed || probe.restore) return;
  const fetch_ = window.fetch;
  const fetches = (probe.fetches = /** @type {{ at: number, by: number }[]} */ ([]));
  /** @type {typeof fetch} */
  const hook = (input, init) => {
    if (!probe.closed && String(input).endsWith("/feed/retried")) fetches.push({ at: performance.now(), by: w.__timerRunning() });
    return fetch_.call(window, input, init);
  };
  probe.restore = () => {
    if (window.fetch === hook) window.fetch = fetch_;
  };
  window.fetch = hook;
}

export function stopRetryFetch() {
  const w = /** @type {any} */ (window);
  const probe = (w.__retriedFetchProbe ??= {});
  // The driver's setup call may still arrive after its deadline and this cleanup.
  probe.closed = true;
  probe.restore?.();
  delete probe.restore;
  delete probe.fetches;
}

/** @param {import("@playwright/test").Browser} browser */
export async function idleFeedDisconnect(browser) {
  const page = await driverStep("idle feed: open an isolated page", browser.newPage());
  await withCleanup(async () => {
    await driverStep("idle feed: visit the Watchlist fixture", page.goto(base + "/smoke/quoted"));
    const result = await driverStep("idle feed: open and close a native EventSource", page.evaluate(async () => {
      const path = "/smoke/feed/idle";
      const readers = async () => {
        const result = await fetch(path + "/readers", { cache: "no-store", signal: AbortSignal.timeout(1000) });
        if (!result.ok) throw new Error("idle feed reader count was unavailable");
        return /** @type {number} */ (await result.json());
      };
      const before = await readers();
      const source = new EventSource(path);
      let open;
      try {
        await new Promise((resolve, reject) => {
          const timer = setTimeout(() => reject(new Error("idle feed did not open")), 5000);
          source.onopen = () => { clearTimeout(timer); resolve(undefined); };
          source.onerror = () => { clearTimeout(timer); reject(new Error("idle feed failed to open")); };
        });
        open = await readers();
      } finally {
        source.close();
      }
      let after = await readers();
      for (const until = performance.now() + 5000; after !== 0 && performance.now() < until;) {
        await new Promise((resolve) => setTimeout(resolve, 50));
        after = await readers();
      }
      return { before, open, after };
    }), 14_000);
    check("closing an idle EventSource promptly releases the server's reader",
      result.before === 0 && result.open === 1 && result.after === 0, JSON.stringify(result));
  }, () => driverStep("idle feed: close the isolated page", page.close()));
}

export function feedRecovery(page, errors, located) {
  const wasLocated = located.value;
  /** @type {Map<string, { stop: () => Promise<string>, remove: () => Promise<void> }>} */
  const feeds = new Map();
  return withCleanup(() => recoveryCases(page, errors, located, feeds), () => cleanUp(
    () => { located.value = wasLocated; },
    ...Array.from(feeds.values(), (feed) => feed.remove),
  ));
}

/** @param {Map<string, { stop: () => Promise<string>, remove: () => Promise<void> }>} feeds */
async function recoveryCases(page, errors, located, feeds) {
  // A feed whose stream refuses the cursor its own snapshot gives as it opens (here every stream
  // is `sync`, as when one URL serves more than one feed) loads the snapshot again after a backoff
  // that doubles (1 s, then 2 s), not straight away in a loop, and stops when its signal aborts
  // (#1067). A `sync` that comes later on a stream (a server restarted, its cursor gone) loads the
  // snapshot at once.
  /**
   * Subscribes to a feed of the smoke's own at `/feed/{name}` and counts what it asks for: the
   * `n`th stream is answered `stream(n)` (a body, or a status with no stream), or sent to
   * `forward`, and the `n`th snapshot `snapshot(n)`'s status (200: epoch `a`, seq 1, no rows, or
   * `body(n)`).
   * @param {string} name @param {(n: number) => string | { status: number }} stream
   * @param {{ forward?: string, snapshot?: (n: number) => number, body?: (n: number) => string, stopOnSync?: boolean, stopOnLive?: number, stopOnPatch?: number, throwOnReconnect?: boolean, randomDraws?: number[], watchSync?: boolean, relative?: boolean, origin?: boolean }} [options]
   */
  const feedTimes = async (name, stream, { forward, snapshot, body, stopOnSync, stopOnLive, stopOnPatch, throwOnReconnect, randomDraws, watchSync, relative, origin } = {}) => {
    const times = { snapshots: /** @type {number[]} */ ([]), streams: 0, streamsAt: /** @type {number[]} */ ([]), since: /** @type {(string | null)[]} */ ([]) };
    const label = `feed ${name}`;
    const root = origin ? new URL("/", page.url()).href : "";
    const snapshotRoute = watchRoute(page, `${label} snapshot`, origin ? root : `**/feed/${name}`, (route) => {
      times.snapshots.push(Date.now());
      const status = snapshot?.(times.snapshots.length) ?? 200;
      return deliverFixture(`${label}: deliver snapshot`, route, { status, contentType: "application/json", body: status === 200 ? (body?.(times.snapshots.length) ?? '{"epoch":"a","seq":1,"rows":[]}') : "{}" });
    });
    const liveRoute = watchRoute(page, `${label} live`, origin ? `${root}live*` : `**/feed/${name}/live*`, (route) => {
      times.streams += 1;
      times.streamsAt.push(Date.now());
      times.since.push(new URL(route.request().url()).searchParams.get("since"));
      if (forward) return driverStep(`${label}: forward live request`, route.continue({ url: forward }));
      const answer = stream(times.streams);
      return deliverFixture(`${label}: deliver live response`, route, typeof answer !== "string"
        ? { status: answer.status, body: "" }
        : { status: 200, headers: { "content-type": "text/event-stream" }, body: answer });
    });
    let installingLive = false, starting = false;
    /** @type {Promise<string> | undefined} */
    let stopping;
    const stop = () => stopping ??= driverStep(`${label}: stop subscription`, page.evaluate((name) => {
      const w = /** @type {any} */ (window);
      w.__feeds ??= {};
      // Reserve an aborted entry even if the earlier driver call has not yet begun in the page.
      const feed = w.__feeds[name] ??= { stop: new AbortController(), states: [] };
      feed.stop.abort();
      return /** @type {string} */ (feed.states.join(" "));
    }, name));
    const remove = () => cleanUp(
      async () => { if (starting && !stopping) await stop(); },
      () => installingLive ? liveRoute.remove() : undefined,
      snapshotRoute.remove,
    );
    feeds.set(name, { stop, remove });
    await snapshotRoute.install();
    installingLive = true;
    await liveRoute.install();
    starting = true;
    await driverStep(`${label}: start subscription`, page.evaluate(async ({ name, stopOnSync, stopOnLive, stopOnPatch, throwOnReconnect, randomDraws, watchSync, relative, origin }) => {
      const w = /** @type {any} */ (window);
      w.__feeds ??= {};
      if (w.__feeds[name]?.stop.signal.aborted) return;
      const stop = new AbortController();
      const feed = (w.__feeds[name] = { stop, states: /** @type {string[]} */ ([]), patches: /** @type {number[]} */ ([]), snapshots: 0, lastPatchAt: 0, moved: false, syncFetches: /** @type {boolean[]} */ ([]) });
      // The import may finish after the driver deadline and the case's stop. Do not subscribe then.
      const { subscribe } = /** @type {any} */ (await import(/** @type {HTMLScriptElement} */ (document.querySelector('script[type="module"][src$="/corten.js"]')).src));
      if (stop.signal.aborted) return;
      const url = `/feed/${name}`;
      if (relative) {
        const original = location.href;
        const form = document.createElement("form");
        form.name = "baseURI";
        document.body.append(form);
        stop.signal.addEventListener("abort", () => {
          form.remove();
          history.replaceState(history.state, "", original);
        }, { once: true });
      }
      if (randomDraws) {
        const random = Math.random;
        Math.random = () => randomDraws.shift() ?? random();
        stop.signal.addEventListener("abort", () => { Math.random = random; }, { once: true });
      }
      if (watchSync) {
        const fetch_ = window.fetch;
        window.fetch = (input, init) => {
          if (new URL(String(input), document.baseURI).pathname === url) {
            const got = w.__syncSource;
            feed.syncFetches.push(!!got && new URL(got.url).pathname === `${url}/live` && w.__timerRunning() < 0);
          }
          return fetch_.call(window, input, init);
        };
        stop.signal.addEventListener("abort", () => { window.fetch = fetch_; }, { once: true });
      }
      let live = 0;
      subscribe(
        origin ? location.origin : relative ? `.${url}` : url,
        {
          snapshot: () => void (feed.snapshots += 1),
          patch: (/** @type {unknown} */ _, /** @type {number} */ seq) => {
            feed.patches.push(seq);
            feed.lastPatchAt = performance.now();
            if (relative && feed.patches.length === 1) {
              history.replaceState(history.state, "", "/feed-moved/");
              feed.moved = location.pathname === "/feed-moved/";
            }
            if (seq === stopOnPatch) stop.abort();
          },
          status: (/** @type {string} */ s) => {
            feed.states.push(s);
            if (s === "syncing" && stopOnSync) stop.abort();
            // A routed response ends as soon as its body is sent. Stop at the last expected open
            // rather than letting that fixture EOF start a new, unrelated reconnect.
            if (s === "live" && ++live === stopOnLive) stop.abort();
            if (s === "reconnecting" && throwOnReconnect) throw new Error("watchlist smoke: status handler threw");
          },
        },
        { signal: stop.signal },
      );
    }, { name, stopOnSync, stopOnLive, stopOnPatch, throwOnReconnect, randomDraws, watchSync, relative, origin }));
    return times;
  };
  /** Aborts the subscription and gives its status calls. @param {string} name */
  const stopFeed = (name) => feeds.get(name).stop();
  /** How many snapshots the subscription handed to `snapshot`. @param {string} name */
  const feedSnapshots = (name) => driverStep(`feed ${name}: read the snapshot count`, page.evaluate((name) => /** @type {number} */ ((/** @type {any} */ (window)).__feeds[name].snapshots), name));
  /** The seqs the subscription handed to `patch`. @param {string} name */
  const feedPatches = (name) => driverStep(`feed ${name}: read the applied patches`, page.evaluate((name) => /** @type {number[]} */ ((/** @type {any} */ (window)).__feeds[name].patches), name));
  /** Waits until the subscription has gone live `times` times. @param {string} name @param {number} times */
  const feedLive = (name, times, timeout = 5000) =>
    observe(`feed ${name}: wait for live state`, page
      .waitForFunction(
        ([name, times]) => (/** @type {any} */ (window)).__feeds[name].states.filter((/** @type {string} */ s) => s === "live").length >= times,
        /** @type {[string, number]} */ ([name, times]),
        { timeout },
      ), timeout);
  /** @param {string} name */
  const unrouteFeed = async (name) => {
    const feed = feeds.get(name);
    feeds.delete(name);
    await feed?.remove();
  };
  /** Read the timers requested at the errors and which timer actually opened each source. @param {string} name */
  const retryTrace = (name) => driverStep(`feed ${name}: read the retry timers`, page.evaluate((name) => {
    const w = /** @type {any} */ (window);
    const sources = w.__sources
      .filter((/** @type {EventSource} */ s) => new URL(s.url).pathname === `/feed/${name}/live`)
      .map((/** @type {any} */ s) => ({ opened: /** @type {number} */ (s.openedAt), closed: /** @type {number | null} */ (s.closedAt ?? null), next: /** @type {number | undefined} */ (s.nextTimer), by: /** @type {number} */ (s.openedBy) }));
    const timers = /** @type {number[]} */ (w.__timers);
    // The runtime's listener runs after the smoke's in the same error dispatch.
    const asked = sources.map((s) => (s.next === undefined ? null : (timers[s.next] ?? null)));
    const feed = w.__feeds[name];
    return { sources, asked, lastPatchAt: /** @type {number} */ (feed.lastPatchAt), moved: feed.moved === true };
  }, name));
  const refusedFeed = await feedTimes("refused", () => 'event: sync\ndata: {"reason":"cursor-expired"}\n\n');
  for (const end = Date.now() + 6000; refusedFeed.snapshots.length < 3 && Date.now() < end; ) await delay(50);
  const refusedAt = refusedFeed.snapshots.slice(0, 3);
  const refusedStates = await stopFeed("refused");
  // Count through the same wait so a stray fetch has time to deliver its snapshot.
  const aborted = await feedTimes("aborted", () => "", { stopOnSync: true });
  // The next snapshot was due 4 s after the third: wait past it with the routes still counting.
  await delay(5000);
  await unrouteFeed("refused");
  const abortedStates = await stopFeed("aborted");
  const delivered = await feedSnapshots("aborted");
  await unrouteFeed("aborted");
  check(
    "aborting from syncing neither requests nor delivers a snapshot",
    abortedStates === "syncing" && aborted.snapshots.length === 0 && delivered === 0 && aborted.streams === 0,
    `${abortedStates}; ${aborted.snapshots.length} requested, ${delivered} delivered, ${aborted.streams} streams`,
  );
  const gaps = refusedAt.slice(1).map((at, i) => at - refusedAt[i]);
  check(
    "a feed whose stream refuses its own snapshot's cursor backs off 1 s then 2 s, and stops when its signal aborts",
    gaps.length === 2 && gaps[0] >= 900 && gaps[0] < 1700 && gaps[1] >= 1900 && gaps[1] < 2800 && refusedFeed.snapshots.length === 3 && !refusedStates.includes("syncing syncing"),
    `snapshots ${gaps.map((g) => `+${g} ms`).join(", ")}, ${refusedFeed.snapshots.length - refusedAt.length} in the 5 s after the abort; ${refusedStates}`,
  );
  // Reconnects that answer sync load another snapshot at once, but snapshots cannot repeatedly
  // rearm prompt retries or reset the backoff when the stream keeps opening and dropping empty.
  const quietFeed = await feedTimes("quiet", (n) =>
    n % 2 ? "retry: 1000\n\n" : 'event: sync\ndata: {"reason":"cursor-expired"}\n\n',
    { stopOnLive: 11, watchSync: true, randomDraws: [0.2, 0.8, 0.4, 0.6] },
  );
  const quietLive = await feedLive("quiet", 11, 45_000);
  await stopFeed("quiet");
  await unrouteFeed("quiet");
  const quiet = await retryTrace("quiet");
  const quietDrops = [0, 2, 4, 6, 8];
  const quietWaits = quietDrops.map((i) => quiet.asked[i]);
  const quietSync = quietFeed.snapshots[1] - quietFeed.streamsAt[1];
  const quietFetches = await driverStep("feed quiet: read sync dispatches",
    page.evaluate(() => /** @type {boolean[]} */ ((/** @type {any} */ (window)).__feeds.quiet.syncFetches)));
  check(
    "a reconnected sync loads its snapshot at once, but repeated quiet drops and syncs still back off",
    quietLive && quietFeed.snapshots.length === 6 && quietFeed.streams === 11 &&
      quietFetches.join() === "false,true,true,true,true,true" &&
      quietWaits.join() === "0,1050,1200,1100,2150" &&
      quietDrops.every((i) => quiet.sources[i + 1]?.by === quiet.sources[i]?.next),
    `${quietFeed.snapshots.length} snapshots, ${quietFeed.streams} streams, fetched in sync handler: ${quietFetches.join(", ")}; first resnapshot +${quietSync} ms after reconnect; retry timers ${quietWaits.join(", ")} ms`,
  );
  // A feed reset while its stream is open: the first connection stays open, and 1.5 s after it
  // opened the server sends `sync`. A server of the smoke's own holds the stream (a route cannot
  // answer in two parts); later streams are held open with nothing on them.
  const resetName = "a sync on a stream open longer than its first moments loads the snapshot at once";
  const steadyName = "a quiet stream earns another immediate retry across any resnapshot path or a drop";
  if (engine === "webkit") {
    skip(resetName, "a routed request is cross-origin there");
    skip(steadyName, "a routed request is cross-origin there");
  } else {
    /** @type {number[]} */
    const syncsSent = [];
    let streamsOpened = 0;
    let steadyOpens = 0;
    /** @type {import("node:http").ServerResponse | undefined} */
    let steadyStream;
    /** @type {ReturnType<typeof setTimeout> | undefined} */
    let syncTimer;
    const wasLocated = located.value;
    const resetServer = http.createServer((req, res) => {
      res.writeHead(200, { "content-type": "text/event-stream", "cache-control": "no-store" });
      res.write("retry: 1000\n\n");
      if (req.url === "/steady") {
        ++steadyOpens;
        if (steadyOpens <= 7 && steadyOpens % 2) res.end();
        else if (steadyOpens <= 8) steadyStream = res;
        return;
      }
      if (++streamsOpened === 1)
        syncTimer = setTimeout(() => {
          syncsSent.push(Date.now());
          res.end('event: sync\ndata: {"reason":"cursor-expired"}\n\n');
        }, 1500);
    });
    await withCleanup(async () => {
      const listening = once(resetServer, "listening");
      resetServer.listen(0, "127.0.0.1");
      await driverStep("feed reset: listen for live requests", listening);
      const resetPort = /** @type {import("node:net").AddressInfo} */ (resetServer.address()).port;
      const feed = await feedTimes("reset", () => "", { forward: `http://127.0.0.1:${resetPort}/live` });
      for (const end = Date.now() + 5000; feed.snapshots.length < 2 && Date.now() < end; ) await delay(50);
      await stopFeed("reset");
      const resetGap = feed.snapshots.length === 2 && syncsSent.length ? feed.snapshots[1] - syncsSent[0] : NaN;
      check(resetName, feed.snapshots.length === 2 && resetGap < 500, `${feed.snapshots.length} snapshots, the second ${resetGap} ms after the sync was sent`);

      located.value = true;
      const loggedAt = errors.length;
      let badSent = 0;
      const steady = await feedTimes("steady", () => "", { forward: `http://127.0.0.1:${resetPort}/steady`, stopOnLive: 9 });
      const settle = async (/** @type {number} */ n, /** @type {string} */ body) => {
        if (!(await feedLive("steady", n))) return false;
        // Wait from the browser's open, not from the server sending headers.
        await delay(1100);
        if (n === 6) badSent = Date.now();
        steadyStream?.end(body);
        return true;
      };
      const steadyLive = await settle(2, 'event: sync\ndata: {"reason":"cursor-expired"}\n\n') &&
        await settle(4, 'event: patch\nid: a-3\ndata: {"seq":3,"changes":[]}\n\n') &&
        await settle(6, 'event: patch\ndata: {}\n\n') && await settle(8, "") && await feedLive("steady", 9);
      await stopFeed("steady");
      const trace = await retryTrace("steady");
      const drops = [0, 2, 4, 6, 7];
      const badWait = steady.snapshots[3] - badSent;
      const reported = errors[loggedAt] ?? "";
      const logged = errors.length === loggedAt + 1 && (reported.includes("feed /feed/steady sent a bad patch") ||
        (engine === "firefox" && /^Error at \S+\/corten\.js$/.test(reported)));
      if (logged) errors.splice(loggedAt, 1);
      check(steadyName, steadyLive && steady.snapshots.length === 4 && steadyOpens === 9 &&
        logged && badWait >= 900 && drops.every((i) => trace.asked[i] === 0) &&
        drops.every((i) => trace.sources[i + 1]?.by === trace.sources[i]?.next) &&
        (await feedPatches("steady")).length === 0,
      `${steadyOpens} streams, ${steady.snapshots.length} snapshots, retry timers ${trace.asked.join(", ")} ms, bad patch resnapshot after ${badWait} ms`);
    }, () => cleanUp(
      () => unrouteFeed("steady"),
      () => unrouteFeed("reset"),
      () => {
        located.value = wasLocated;
        clearTimeout(syncTimer);
        return closeResetServer(resetServer);
      },
    ));
  }

  const callbackStart = errors.length;
  const throwing = await feedTimes("throwing", () => "retry: 1000\n\n", { stopOnLive: 2, throwOnReconnect: true });
  const throwingLive = await feedLive("throwing", 2);
  await stopFeed("throwing");
  await unrouteFeed("throwing");
  const callbackErrors = errors.slice(callbackStart);
  check("a status handler throwing on reconnect does not strand the feed",
    throwingLive && throwing.streams === 2 && throwing.snapshots.length === 1 &&
      callbackErrors.length === 1 && callbackErrors[0].includes("watchlist smoke: status handler threw"),
    `${throwing.streams} streams; ${callbackErrors.join(" | ")}`);
  if (callbackErrors.length === 1 && callbackErrors[0].includes("watchlist smoke: status handler threw")) errors.splice(callbackStart, 1);

  // subscribe()'s other recovery paths (#1068). A patch already applied is dropped, and one that
  // skips a seq loads a new snapshot: seq 2, 2 again, 3, then 5.
  const feedsLogged = errors.length;
  located.value = true;
  /** @param {number} seq */
  const patchEvent = (seq) => `event: patch\nid: a-${seq}\ndata: {"seq":${seq},"changes":[]}\n\n`;
  const gapFeed = await feedTimes("gap", (n) => (n === 1 ? `${patchEvent(2)}${patchEvent(2)}${patchEvent(3)}${patchEvent(5)}` : "retry: 60000\n\n"), { stopOnLive: 2 });
  const gapLive = await feedLive("gap", 2);
  const gapPatches = await feedPatches("gap");
  const gapStates = await stopFeed("gap");
  await unrouteFeed("gap");
  checkFeedOutcome(
    "a patch that skips a seq loads a new snapshot, and a patch already applied is dropped",
    gapFeed.snapshots.length === 2 && gapFeed.streams === 2 && gapPatches.join() === "2,3" && gapFeed.since[1] === "a-1" && gapStates.startsWith("syncing live syncing live"),
    `${gapFeed.snapshots.length} snapshots, patches ${gapPatches.join(",")}, second stream since ${gapFeed.since[1]}; ${gapStates}`,
    !gapLive && "live state poll timed out after 5 s",
  );
  const dropped = await feedTimes("dropped", (n) => `retry: 1000\n\n${patchEvent(n + 1)}`, { stopOnPatch: 3, relative: true });
  const caughtUp = await observe("feed dropped: wait for the replayed patch",
    page.waitForFunction(() => (/** @type {any} */ (window)).__feeds.dropped.patches.includes(3), undefined, { timeout: 5000 }), 5000);
  const droppedPatches = await feedPatches("dropped");
  await stopFeed("dropped");
  await unrouteFeed("dropped");
  const drop = await retryTrace("dropped");
  const catchUpMs = Math.round(drop.lastPatchAt - (drop.sources[0]?.closed ?? NaN));
  check(
    "a relative feed ignores a form named baseURI and replays on a zero-delay timer from its original URL after navigation",
    drop.moved && caughtUp && dropped.snapshots.length === 1 && dropped.streams === 2 && dropped.since[1] === "a-2" &&
      droppedPatches.join() === "2,3" && drop.sources.length === 2 && drop.asked[0] === 0 &&
      drop.sources[1].by === drop.sources[0].next,
    `replayed after ${catchUpMs} ms, waited ${drop.asked.map((ms) => ms?.toFixed(1) ?? "-").join(", ")} ms, page moved: ${drop.moved}; ${dropped.snapshots.length} snapshots, ${dropped.streams} streams since ${dropped.since.join(" ")}, patches ${droppedPatches.join()}`,
  );
  const root = await feedTimes("root", () => patchEvent(2), { origin: true, stopOnPatch: 2 });
  const rootLive = await feedLive("root", 1);
  await stopFeed("root");
  await unrouteFeed("root");
  check("a feed at the bare origin opens /live rather than //live",
    rootLive && root.snapshots.length === 1 && root.streams === 1 && root.since[0] === "a-1",
    `${root.snapshots.length} snapshots, ${root.streams} requests to /live since ${root.since.join(" ")}`);
  // Drop a live stream after seq 2. Send both 503s and an empty, short-lived stream during
  // the outage. Once a stream resumes and applies seq 3, another drop gets the quick retry again.
  const failedFeed = await feedTimes("failed", (n) =>
    n === 1 ? `retry: 1000\n\n${patchEvent(2)}` : n === 3 ? "retry: 1000\n\n" : n === 7 ? `retry: 1000\n\n${patchEvent(3)}` : n <= 6 ? { status: 503 } : "retry: 60000\n\n",
    { stopOnLive: 4, randomDraws: [0, 0.8, 0.4, 0.2, 0.6] },
  );
  // Long enough for a loaded browser that runs each timer seconds late; it ends once live.
  const failedLive = await feedLive("failed", 4, 60_000);
  const failedPatches = await feedPatches("failed");
  const failedStates = await stopFeed("failed");
  await unrouteFeed("failed");
  // Record the delay requested in the error dispatch, and verify that exact timer opens
  // the next source. A loaded browser can run a timer late (#1102), so wall time has no upper bound.
  const failedAt = await retryTrace("failed");
  const waits = [0, 1, 2, 3, 4, 5, 6];
  const failedAsked = failedAt.asked.slice(0, 7);
  const failedGaps = waits.map((i) => Math.round((failedAt.sources[i + 1]?.opened ?? NaN) - (failedAt.sources[i]?.closed ?? NaN)));
  check(
    "a live feed retries immediately from its cursor, backs off with jitter through an outage, then retries immediately again after a patch",
    failedFeed.snapshots.length === 1 &&
      failedFeed.streams === 8 &&
      failedFeed.since.slice(1, 7).every((since) => since === "a-2") &&
      failedFeed.since[7] === "a-3" &&
      failedPatches.join() === "2,3" &&
      failedAt.sources.length === 8 &&
      failedAsked.join() === "0,1000,1200,1100,2050,2150,0" &&
      // Each next source opened by the timer set at the preceding error, and not sooner
      // (5 ms for the clocks' granularity). The runtime opens it inside that timer's callback
      // (`retry(() => listen(..))`); a wait added before it would fail this link, not the backoff.
      waits.every((i) => failedAt.sources[i + 1]?.by === failedAt.sources[i]?.next) &&
      failedGaps.every((gap, i) => gap >= /** @type {number} */ (failedAsked[i]) - 5) &&
      failedLive &&
      failedStates.includes("reconnecting live"),
    `${failedLive ? "live 4 times" : "not live 4 times within 60 s"}, ${failedFeed.snapshots.length} snapshots, ${failedFeed.streams} streams since ${failedFeed.since.join(" ")}, ${failedAt.sources.length} sources, waits asked ${failedAsked.map((ms) => ms?.toFixed(1) ?? "-").join(", ")} ms and taken ${failedGaps.join(", ")} ms; ${failedStates}`,
  );
  // A snapshot that fails is fetched again on the same schedule, counted with the stream's errors:
  // four fail, so the runtime waits 1, 1, 1 then 2 s, and the fifth loads. A loaded snapshot starts
  // the count again, so its stream, answered with a 503, is listened to again after 1 s (2 s if the
  // count went on), and the feed goes live. Each snapshot request and source records the timer
  // whose callback started it, which must be the one set after the failure before it.
  const { retriedFeed, retriedLive, retriedStates, retriedAt } = await withCleanup(async () => {
    await driverStep("feed retried: record fetch timers", page.evaluate(recordRetryFetch));
    const retriedFeed = await feedTimes("retried", (n) => (n === 1 ? { status: 503 } : "retry: 60000\n\n"), { snapshot: (n) => (n <= 4 ? 500 : 200), stopOnLive: 1 });
    // Long enough for a loaded browser that runs each timer seconds late; it ends once live.
    const retriedLive = await feedLive("retried", 1, 60_000);
    const retriedStates = await stopFeed("retried");
    await unrouteFeed("retried");
    const retriedAt = await driverStep("feed retried: read the retry timers", page.evaluate(() => {
      const w = /** @type {any} */ (window);
      const timers = /** @type {number[]} */ (w.__timers);
      const fetches = /** @type {{ at: number, by: number }[]} */ (w.__retriedFetchProbe.fetches);
      const sources = w.__sources
        .filter((/** @type {EventSource} */ s) => s.url.includes("/feed/retried/live"))
        .map((/** @type {any} */ s) => ({ next: /** @type {number | undefined} */ (s.nextTimer), by: /** @type {number} */ (s.openedBy) }));
      // The timer that started each later snapshot request, then the one that started the second source.
      const by = [...fetches.slice(1).map((f) => f.by), sources[1]?.by ?? -1];
      return { fetches, sources, by, asked: by.map((i) => (i >= 0 ? (timers[i] ?? null) : null)) };
    }));
    return { retriedFeed, retriedLive, retriedStates, retriedAt };
  }, () => cleanUp(
    () => unrouteFeed("retried"),
    () => driverStep("feed retried: restore fetch", page.evaluate(stopRetryFetch)),
  ));
  const retriedGaps = retriedAt.fetches.slice(1).map((f, i) => Math.round(f.at - retriedAt.fetches[i].at));
  check(
    "a snapshot that fails is fetched again after 1, 1, 1 then 2 s, and a loaded snapshot starts the count again: its stream's error waits 1 s",
    retriedFeed.snapshots.length === 5 &&
      retriedAt.fetches.length === 5 &&
      retriedFeed.streams === 2 &&
      retriedAt.sources.length === 2 &&
      retriedAt.asked.join() === "1000,1000,1000,2000,1000" &&
      // Each request after the first started by a timer, the source after the 503 by the one set as it closed.
      retriedAt.by.every((i) => i >= 0) &&
      new Set(retriedAt.by).size === 5 &&
      retriedAt.sources[1].by === retriedAt.sources[0].next &&
      // Not sooner than asked (5 ms for the clock's granularity), from one request's start to the next.
      retriedGaps.every((gap, i) => gap >= /** @type {number} */ (retriedAt.asked[i]) - 5) &&
      retriedLive &&
      retriedStates.startsWith("syncing reconnecting live"),
    `${retriedLive ? "live" : "not live within 60 s"}, ${retriedFeed.snapshots.length} snapshots, ${retriedFeed.streams} streams, waits asked ${retriedAt.asked.join(", ")} ms, snapshot requests ${retriedGaps.map((g) => `+${g} ms`).join(", ")}; ${retriedStates}`,
  );
  // An answer that is JSON but not a snapshot (no epoch) is a failed snapshot: never handed to the
  // script, logged, and fetched again after 1 s (#1039).
  const malformedFeed = await feedTimes("malformed", () => "retry: 60000\n\n", { body: (n) => (n === 1 ? '{"seq":1,"rows":[]}' : '{"epoch":"a","seq":1,"rows":[]}'), stopOnLive: 1 });
  const malformedLive = await feedLive("malformed", 1, 60000);
  const malformedSnapshots = await feedSnapshots("malformed");
  const malformedStates = await stopFeed("malformed");
  await unrouteFeed("malformed");
  const malformedGap = malformedFeed.snapshots.length === 2 ? malformedFeed.snapshots[1] - malformedFeed.snapshots[0] : NaN;
  checkFeedOutcome(
    "a snapshot that is not one is not handed to the script, and is fetched again no sooner than 1 s",
    malformedFeed.snapshots.length === 2 && malformedSnapshots === 1 && malformedGap >= 900 && malformedFeed.streams === 1 && malformedStates.startsWith("syncing live"),
    `${malformedFeed.snapshots.length} fetched, ${malformedSnapshots} handed on, +${malformedGap} ms, ${malformedFeed.streams} streams; ${malformedStates}`,
    !malformedLive && "live state poll timed out after 60 s",
  );
  // A patch that is not one (not JSON, then an upsert with no value) lost its write: the snapshot
  // is loaded again, after 1 s and then 2 s while the next stream's patch is not one either, and a
  // good patch after that is applied (#1039). Its stream is closed, so the browser does not resume it.
  const rejectedFeed = await feedTimes("rejected", (n) =>
    n === 1
      ? "event: patch\nid: a-2\ndata: <html>\n\n"
      : n === 2
        ? 'event: patch\nid: a-2\ndata: {"seq":2,"changes":[{"op":"upsert","id":"x"}]}\n\n'
        : `retry: 60000\n\n${patchEvent(2)}`,
    { stopOnPatch: 2 },
  );
  const rejectedLive = await feedLive("rejected", 3, 60000);
  // The third stream's patch comes in a task after it opens.
  const rejectedSawPatch = await observe("feed rejected: wait for the recovered patch",
    page.waitForFunction((name) => (/** @type {any} */ (window)).__feeds[name].patches.length > 0, "rejected", { timeout: 5000 }), 5000);
  const rejectedPatches = await feedPatches("rejected");
  const rejectedStates = await stopFeed("rejected");
  await unrouteFeed("rejected");
  const rejectedGaps = rejectedFeed.snapshots.slice(1).map((at, i) => at - rejectedFeed.snapshots[i]);
  // Each wait is bounded below only: a loaded browser runs a timer late, as #1102 found.
  checkFeedOutcome(
    "a patch that is not one is not handed to the script: the snapshot loads again no sooner than 1 s, then 2 s, and the next good patch applies",
    rejectedFeed.snapshots.length === 3 &&
      rejectedFeed.streams === 3 &&
      rejectedGaps[0] >= 900 &&
      rejectedGaps[1] >= 1900 &&
      rejectedPatches.join() === "2" &&
      rejectedStates.startsWith("syncing live syncing live syncing live"),
    `${rejectedFeed.snapshots.length} snapshots, ${rejectedFeed.streams} streams, ${rejectedGaps.map((g) => `+${g} ms`).join(", ")}, patches ${rejectedPatches.join(",")}; ${rejectedStates}`,
    !rejectedLive && "live state poll timed out after 60 s",
    !rejectedSawPatch && "patch poll timed out after 5 s",
  );
  // The browsers' own errors for the 503 streams and the 500 snapshot are the point of these
  // checks, not faults, and the runtime logs the failed snapshot once (Firefox gives the logged
  // error's text as `Error`, so there it is known by coming from the runtime).
  located.value = false;
  const feedErrors = errors.slice(feedsLogged).filter((e) => !/(can.t establish a connection to the server at|Failed to load resource: .* at) \S+\/feed\/(failed|retried)\b/.test(e));
  const snapshotLogged = feedErrors.filter((e) =>
    /^(Error: )?corten: feed \/feed\/(retried answered 500|malformed sent no snapshot|rejected sent a bad patch)\b|^Error at \S+\/corten\.js$/.test(e),
  );
  const logged = (/** @type {RegExp} */ text) => snapshotLogged.filter((e) => text.test(e)).length;
  check(
    "a snapshot that fails, one that is not a snapshot and each patch that is not one are logged once",
    snapshotLogged.length === 7 &&
      // Firefox gives each as `Error`, from the runtime.
      (snapshotLogged.every((e) => e.startsWith("Error at ")) || (logged(/retried answered 500/) === 4 && logged(/malformed sent no snapshot/) === 1 && logged(/rejected sent a bad patch/) === 2)),
    feedErrors.join(" | ") || "nothing logged",
  );
  const feedOthers = feedErrors.filter((e) => !snapshotLogged.includes(e));
  // Checked here, while their text names where each came from, and not again at the end.
  check("the feed checks log no other console error", feedOthers.length === 0, feedOthers.join(" | "));
  errors.splice(feedsLogged);
}
