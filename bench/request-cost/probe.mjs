// Starts the probe held to one CPU, under callgrind or not, and talks HTTP/1.1 to it.
import { execFile, execFileSync, spawn } from "node:child_process";
import { EventEmitter, on, once } from "node:events";
import { createReadStream, existsSync, mkdtempSync, readdirSync, readFileSync, statSync } from "node:fs";
import { createInterface } from "node:readline";
import { checkDiscardReads, discardPlan, discardTask, DISCARD_SEQUENCE, expectContinue } from "./abandoned-upload.mjs";
import { checkClosingDrains, closingDrainPlan } from "./closing-drain.mjs";
import { checkBodyResetTrace, followBodyResets, resetPlan } from "./body-reset.mjs";
import { checkResetOwnFile, resetOwnPlan } from "./reset-own.mjs";
import { warmDumpStart, warmDumpEnd } from "./socket-events.mjs";
import { checkFinReplies, quietCalls, witnessedQuiet } from "./fin-reply.mjs";
import { checkOfferWrites, offerCalls } from "./stalled-offer.mjs";
import { checkFeedClose, followFeeds, checkPostReads, checkRefusalClose, checkSplitReads, followReads } from "./split-reads.mjs";
import net from "node:net";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { setTimeout as sleep } from "node:timers/promises";
import { promisify } from "node:util";
import { instructions, requestedSnapshot, watchProfile, watchSweep } from "./allocations.mjs";
import { COUNTED, TURNOVER_ALLOCATION_PACE, WARM, alone, keptWarm } from "./figures.mjs";
import { REFUSAL, builtWithoutOwnHttp1 } from "./own-http1.mjs";
import { abandonedUpload, Answers, cases, fileControl, masked, OFFER_REPLIES, postReadBounds, recorded, resetUpload, SERVER_ALONE_REFUSAL, unexpected, unexpectedFileControl } from "./requests.mjs";

/**
 * The allocator every reading runs with: jemalloc preloaded with the thread cache the image
 * `corten new` writes sets (512 KiB). That image also turns jemalloc's background thread on; here
 * it is off, so whatever the allocator does is done by the thread that asked.
 */
const ALLOCATOR = { LD_PRELOAD: "libjemalloc.so.2", MALLOC_CONF: "background_thread:false,tcache_max:524288", PROBE_ALLOCATOR: "jemalloc" };
const IDLE_FRAME = "IDLE_ALLOCATOR";
// Clock::start caps its tick at 1 s, which the probe's default timeouts reach. Give the
// clock and the connection task 250 ms extra so the tick can forget the last closed watch.
const TURNOVER_SETTLE_MS = 1_250;

/** The probe's non-inlined subscription guard witness, in the serving-thread dump.
 * @param {string} profile */
export function feedReleases(profile) {
  let calls = 0;
  for (const match of profile.matchAll(/^cfn=probe::feed_released(?:'\d+)?\r?\ncalls=([1-9]\d*)[ \t]/gm)) calls += Number(match[1]);
  return calls;
}
const socketStats = promisify(execFile);
const splitCuts = (/** @type {number} */ length) => [37, 2048, length - 2];

/** Wait for Linux to observe that the probe drained bytes from this exact socket.
 * @param {net.Socket} socket @param {number} patience @param {AbortSignal | undefined} deadline */
async function waitForSocketRead(socket, patience, deadline, sample = async () => {
  const { remoteAddress, remotePort, localAddress, localPort } = socket;
  const filter = `src ${remoteAddress}:${remotePort} and dst ${localAddress}:${localPort}`;
  return (await socketStats("ss", ["-4HntiO", filter], { timeout: patience, signal: deadline })).stdout;
}) {
  const until = performance.now() + patience;
  let arrived = false;
  do {
    const stdout = await sample();
    // Linux samples Recv-Q before bytes_received. Only a later sample can prove the drain.
    if (arrived && /^ESTAB\s+0\s/.test(stdout)) return;
    arrived ||= Number(/\bbytes_received:(\d+)/.exec(stdout)?.[1]) === socket.bytesWritten;
  } while (!socket.destroyed && !socket.readableEnded && performance.now() < until);
  throw new Error("the probe did not read the previous piece of the request head");
}

/** @param {import("node:stream").Readable} stdout */
function idleFrames(stdout) {
  const frames = new EventEmitter();
  // Keep at most enough for the four decimal counters and their keys. Discard the rest of any
  // stdout line through LF: an unrelated log can be arbitrarily long without losing the next reply.
  const line = Buffer.alloc(256);
  let bytes = 0;
  stdout.on("data", (/** @type {Buffer} */ chunk) => {
    for (let at = 0; at < chunk.length;) {
      const lf = chunk.indexOf(0x0a, at);
      const end = lf === -1 ? chunk.length : lf;
      const keep = Math.min(end - at, line.length - bytes);
      if (keep > 0) chunk.copy(line, bytes, at, at + keep);
      bytes = Math.min(line.length + 1, bytes + end - at);
      if (lf === -1) break; // Never emit a partial line, even if stdout ends here.
      const text = line.toString("utf8", 0, Math.min(bytes, line.length)).replace(/\r$/, "");
      if (text === IDLE_FRAME || text.startsWith(`${IDLE_FRAME} `)) {
        frames.emit("frame", bytes > line.length ? "" : text.slice(IDLE_FRAME.length + 1));
      }
      bytes = 0;
      at = lf + 1;
    }
  });
  return frames;
}

/**
 * What `start` rejects with when the probe refuses `App::own_http1`, having been built without the
 * feature that calls it (build.sh, against a Corten that has no such method): a case this build
 * cannot run, which is not a failure of the run. `message` is the probe's own line.
 */
export class WithoutOwnHttp1 extends Error {}

/** A configuration not present in the Corten source this probe was built against. */
export class WithoutConfiguration extends Error {}

// The byte driver may die during startup or a synchronous dump. Bind both
// commands to that driver before exec, without wrapping any other readings.
/** @param {string} command @param {string[]} args @returns {[string, string[]]} */
function byteChild(command, args) {
  const script = fileURLToPath(new URL("./byte-window.py", import.meta.url));
  return ["python3", ["-I", script, "--exec", String(process.pid), command, ...args]];
}

/**
 * The probe, serving `configuration` on 127.0.0.1:`port` on CPU `cpu`, with `HOSTS` set to
 * `hosts` or, without it, not set, `PROBE_OWN_HTTP1=1` with `own` or, without it, not set, and
 * `PROBE_ACCESS_LOG=1` with `accessLog` or, without it, not set, whatever this process's
 * environment holds. With `callgrind`, under callgrind writing its profiles to `callgrind.out`,
 * with `callgrind.options` more.
 * @param {string} binary @param {import("./requests.mjs").Case["configuration"]} configuration
 * @param {{ cpu: string, port: number, hosts?: string, own?: boolean, strict?: boolean, accessLog?: boolean, idleMemory?: boolean, byteFile?: string, syscallLog?: string, callgrind?: { out: string, options?: string[], noPageDecay?: boolean, wideCache?: boolean }, deadline?: AbortSignal }} how
 */
export async function start(binary, configuration, { cpu, port, hosts, own, strict, accessLog, callgrind, idleMemory = false, byteFile, syscallLog, deadline }) {
  const under = callgrind ? ["valgrind", "--tool=callgrind", `--callgrind-out-file=${callgrind.out}`, ...(callgrind.options ?? [])] :
    syscallLog ? ["python3", "-I", fileURLToPath(new URL("./trace-probe.py", import.meta.url)), syscallLog] : [];
  /** @type {NodeJS.ProcessEnv} */
  const env = { ...process.env, ...ALLOCATOR };
  if (callgrind?.noPageDecay) env.MALLOC_CONF += ",dirty_decay_ms:-1,muzzy_decay_ms:-1";
  if (callgrind?.wideCache) env.MALLOC_CONF += ",abort_conf:true,tcache_nslots_small_min:1024,tcache_nslots_small_max:1024";
  delete env.HOSTS;
  delete env.PROBE_IDLE_MEMORY;
  delete env.PROBE_REQUESTED_BYTES;
  if (byteFile) env.PROBE_REQUESTED_BYTES = byteFile;
  if (hosts !== undefined) env.HOSTS = hosts;
  delete env.PROBE_OWN_HTTP1;
  if (own) env.PROBE_OWN_HTTP1 = "1";
  delete env.PROBE_ACCESS_LOG;
  if (accessLog) env.PROBE_ACCESS_LOG = "1";
  if (idleMemory) env.PROBE_IDLE_MEMORY = "1";
  const without = own && builtWithoutOwnHttp1(`${binary}.own-http1`);
  // Old probes compile fin-reply out before checking the switch. Ask that same binary for
  // the switch on a mode it recognizes; it must still print the exact refusal and exit 1.
  const modeCheck = without && configuration === "fin-reply" ? "check-mode" : configuration;
  const order = strict ? ["--strict-pipelining"] : [];
  const args = ["-c", cpu, ...under, binary, String(port), modeCheck, ...order];
  const [command, argv] = byteFile ? byteChild("taskset", args) : ["taskset", args];
  const child = spawn(command, argv, {
    env,
    stdio: [syscallLog ? "pipe" : "ignore", idleMemory ? "pipe" : "ignore", "pipe"],
    ...(deadline && !syscallLog && { signal: deadline, killSignal: "SIGKILL" }),
  });
  // Keep the subreaper alive to kill and wait for the whole trace group.
  const abort = () => {
    if (syscallLog) child.stdin.destroy();
    else child.kill("SIGKILL");
  };
  if (syscallLog) {
    child.stdin.on("error", abort);
    deadline?.addEventListener("abort", abort, { once: true });
    child.once("close", () => deadline?.removeEventListener("abort", abort));
    if (deadline?.aborted) abort();
  }
  // Unlike once(child, "exit"), this still waits for the port to be released after an abort error.
  const stopped = (deadline || syscallLog) && new Promise((resolve) => child.once("close", resolve));
  const samples = child.stdout && idleFrames(child.stdout);
  const closed = new AbortController();
  child.stdout?.once("close", () => closed.abort());
  child.stdout?.once("error", () => closed.abort());
  let said = "";
  let late;
  child.stderr.setEncoding("latin1");
  const ready = new Promise((resolve, reject) => {
    late = setTimeout(() => reject(new Error(`the probe did not say READY in 120 s:\n${said}`)), 120_000);
    child.stderr.on("data", (text) => {
      said += text;
      const announced = /^READY ([^\r\n]*)\n/m.exec(said)?.[1];
      if (announced === undefined) return;
      const address = `${configuration} on ${port}`;
      const mode = `own_http1=${own ? "on" : "off"}${strict ? " strict_pipelining=on" : ""}`;
      if (without) reject(new Error("the probe said READY when asked for own_http1 on, but its build record says without"));
      else if (announced === `${address} ${mode}` || (!own && !strict && announced === address)) resolve(undefined);
      else reject(new Error(`the probe did not acknowledge ${mode}: ${announced}`));
    });
    child.on("error", reject);
    // Once its output has closed, so that what it said is all there.
    child.on("close", (status) => {
      clearTimeout(late);
      const refused = without && status === 1 && said.split("\n").includes(REFUSAL);
      const unavailable = configuration === "server-alone" && status === 1 && said.split("\n").includes(SERVER_ALONE_REFUSAL);
      reject(refused ? new WithoutOwnHttp1(REFUSAL) : unavailable ? new WithoutConfiguration(SERVER_ALONE_REFUSAL) : new Error(`the probe stopped before it was ready:\n${said}`));
    });
  });
  try {
    await ready;
  } catch (error) {
    abort();
    if (stopped) await stopped;
    throw error;
  } finally {
    clearTimeout(late);
  }
  return {
    pid: /** @type {number} */ (child.pid),
    /** One counter sweep from the serving thread, without opening an HTTP connection. */
    async memory() {
      if (!samples) throw new Error("the probe was not started for idle memory");
      const signal = AbortSignal.any([closed.signal, AbortSignal.timeout(5000)]);
      let payload;
      try {
        const replies = on(samples, "frame", { signal });
        if (!signal.aborted && !child.kill("SIGUSR1")) closed.abort();
        for await (const [frame] of replies) {
          payload = frame;
          break;
        }
      } catch {
        throw new Error(`the probe did not give an idle allocator sample:\n${said}`);
      }
      let sample;
      try { sample = JSON.parse(payload); } catch { /* refused below */ }
      if (!sample || !Number.isSafeInteger(sample.live) || sample.live < 0 || !Number.isSafeInteger(sample.threadNet) ||
          !Number.isSafeInteger(sample.active) || sample.active < 0 || !Number.isSafeInteger(sample.nanos) || sample.nanos < 0) {
        throw new Error(`the probe gave an invalid idle allocator sample:\n${said}`);
      }
      const { live, threadNet, active, nanos } = sample;
      return { live, threadNet, active, nanos };
    },
    /** Stops the probe and waits until it has. */
    async stop() {
      if (stopped) {
        if (syscallLog) {
          if (!deadline?.aborted) child.stdin.write("s");
          const status = await stopped;
          deadline?.throwIfAborted();
          if (status !== 0) throw new Error("the probe and tracer did not both exit successfully");
          return;
        }
        if (!deadline?.aborted) child.kill("SIGTERM");
        await stopped;
        return;
      }
      if (child.exitCode !== null || child.signalCode !== null) return;
      const exited = once(child, "exit");
      const late = setTimeout(() => child.kill("SIGKILL"), 60_000);
      child.kill("SIGTERM");
      await exited;
      clearTimeout(late);
    },
  };
}

/** One connection to the probe: requests written, answers read one at a time. */
export class Connection {
  #answers;
  /** @type {Buffer[]} */
  #whole = [];
  /** @type {(() => void) | null} */
  #wake = null;
  /** @type {Error | null} */
  #failed = null;
  /** Whether the probe has closed its side, or the connection failed. */
  closed = false;
  /** How long `answer` waits with nothing read, in milliseconds: as long as Corten waits for a request. */
  patience = 30_000;

  /** @param {net.Socket} socket @param {number} port @param {AbortSignal} [deadline] @param {boolean} [bodyless304] */
  constructor(socket, port, deadline, bodyless304 = false) {
    this.#answers = new Answers({ bodyless304 });
    this.socket = socket;
    this.port = port;
    this.deadline = deadline;
    socket.on("data", (chunk) => {
      try {
        this.#whole.push(...this.#answers.push(chunk));
      } catch (error) {
        this.#failed = /** @type {Error} */ (error);
      }
      this.#wake?.();
    });
    const end = () => {
      this.closed = true;
      this.#wake?.();
    };
    socket.on("end", end);
    socket.on("close", end);
    socket.on("error", (error) => {
      this.#failed ??= error;
      end();
    });
  }

  /** @param {number} port @param {string} [from] the client's own address, another of 127.0.0.0/8 @param {AbortSignal} [deadline] @param {boolean} [bodyless304] */
  static async open(port, from, deadline, bodyless304 = false) {
    const socket = net.connect({ host: "127.0.0.1", port, localAddress: from, noDelay: true, signal: deadline });
    await once(socket, "connect");
    return new Connection(socket, port, deadline, bodyless304);
  }

  /** @param {Buffer} bytes */
  write(bytes) {
    this.socket.write(bytes);
  }

  /** Do not write the next piece until the probe has read all bytes through this one. */
  async waitForRead(/** @type {(() => Promise<string>) | undefined} */ sample) {
    await waitForSocketRead(this.socket, this.patience, this.deadline, sample);
  }

  /**
   * The next answer, or an error when nothing has come for `patience`: a request sent on a
   * connection the probe has not accepted is never answered. @returns {Promise<Buffer>}
   */
  async answer() {
    for (;;) {
      if (this.#failed) throw this.#failed;
      const next = this.#whole.shift();
      if (next) return next;
      if (this.closed) throw new Error("the probe closed the connection");
      /** @type {NodeJS.Timeout | undefined} */
      let late;
      const came = await new Promise((resolve) => {
        this.#wake = () => resolve(true);
        late = setTimeout(() => resolve(false), this.patience);
      });
      clearTimeout(late);
      if (!came) throw new Error(`no answer from the probe in ${this.patience / 1000} s`);
    }
  }

  /** Closes the client's side and waits for the probe to close its own. */
  async close() {
    if (this.socket.destroyed) return;
    const gone = once(this.socket, "close");
    this.socket.end();
    await gone;
  }

  /** Abort a kept connection only after the expected answer has been read whole. */
  reset() {
    if (this.#failed) throw this.#failed;
    if (this.closed || this.#whole.length || this.#answers.pending) throw new Error("expected one answer on a kept connection before reset");
    this.socket.resetAndDestroy();
  }

  /** Close after a capture or count, requiring the replies already taken to account for every byte. */
  async finishAnswers() {
    await this.close();
    if (this.#failed) throw this.#failed;
    if (this.#whole.length || this.#answers.pending) throw new Error("bytes after the last answer");
  }
}

/** Opens a connection and checks the case's uncounted first request, if any.
 * @param {string} name @param {number} port @param {string} [from] @param {AbortSignal} [deadline] */
export async function connect(name, port, from, deadline) {
  const connection = await Connection.open(port, from, deadline, cases[name]?.status === 304);
  const before = cases[name]?.before;
  try {
    if (before) await send(connection, before, 1);
    return connection;
  } catch (error) {
    connection.socket.destroy();
    throw error;
  }
}

/** Prove the whole representation and the nonmatching validator before a revalidation capture.
 * @param {Connection} connection @param {string} name @param {number} port */
export async function checkFileRepresentation(connection, name, port) {
  const zstd = name.startsWith("static-304-zstd");
  for (const stale of [false, true]) {
    connection.write(fileControl(port, zstd, stale));
    const wrong = unexpectedFileControl(await connection.answer(), zstd);
    if (wrong) throw new Error(`${name} ${stale ? "stale-validator" : "whole-file"} control: ${wrong}`);
  }
}

/**
 * `count` requests of a case on a connection, `depth` written at a time, each batch after the
 * answers to the one before it; a `count` that `depth` does not divide sends whole batches only
 * (`sent` in figures.mjs). Every answer must be the one the case must get (`unexpected` in
 * requests.mjs) and as long as the first. Resolves to the first answer, masked.
 * @param {Connection} connection @param {string} name @param {number} count @param {number} [depth]
 * @param {ReturnType<typeof followReads>} [reads] Actual socket reads when the probe is under Valgrind.
 * @param {Parameters<typeof unexpected>[2]} [expected] Release-only oracle for an ordinary kept case.
 */
export async function send(connection, name, count, depth = 1, reads, expected) {
  const request = /** @type {typeof cases[string]} */ (cases[name]).request(connection.port);
  const batch = Buffer.concat(Array(depth).fill(request));
  /** @type {Buffer | undefined} */
  let first;
  for (let written = 0; written + depth <= count; written += depth) {
    if (cases[name]?.split) {
      if (depth !== 1) throw new Error(`${name} sends one split head at a time`);
      let from = 0;
      for (const cut of splitCuts(request.length)) {
        connection.write(request.subarray(from, cut));
        if (reads) await reads.through(connection.socket.bytesWritten, connection.patience);
        else await connection.waitForRead();
        from = cut;
      }
      connection.write(request.subarray(from));
    } else connection.write(batch);
    for (let read = 0; read < depth; read += 1) {
      const answer = await connection.answer();
      const wrong = unexpected(name, answer, expected);
      if (wrong) throw new Error(`${name}: ${wrong}\n${answer.subarray(0, 400).latin1Slice()}`);
      // A compressed body may differ between answers; an answer's length does not.
      const same = masked(answer, name.startsWith("static-"));
      first ??= same;
      if (same.length !== first.length) throw new Error(`${name}: an answer of another length than the first`);
    }
  }
  return /** @type {Buffer} */ (first);
}

/** Each request opens a socket: receive the complete answer through server EOF, or reset after the upload prefix or a whole kept answer.
 * @param {string} name @param {number} port @param {number} count @param {number} [patience]
 * @param {{ deadline?: AbortSignal, check?: typeof recorded, pace?: typeof TURNOVER_ALLOCATION_PACE, feedSteps?: ReturnType<typeof followFeeds>, bodySteps?: ReturnType<typeof followBodyResets>, resetRead?: (signal: AbortSignal) => Promise<void>, headRead?: (socket: net.Socket) => Promise<void>, beforeHead?: (signal: AbortSignal) => Promise<void>, firstRead?: (socket: net.Socket) => Promise<void>, heldFin?: {waiting(signal: AbortSignal): Promise<void>, drained(signal: AbortSignal): Promise<void>} }} [how] */
export async function sendEach(name, port, count, patience = 30_000, { deadline, check = recorded, pace, feedSteps, headRead, beforeHead, firstRead, heldFin, resetRead, bodySteps } = {}) {
  const { request: wire, afterPost, quiet, replyAfterFin, discardUpload, closingDrain, bodyReset, stalledOffer } = /** @type {typeof cases[string]} */ (cases[name]);
  const feed = cases[name]?.configuration === "idle-feed";
  const upload = discardUpload ? abandonedUpload(port, true) : bodyReset ? resetUpload(port) : undefined;
  const request = upload ? Buffer.alloc(0) : wire(port);
  const bounds = afterPost && postReadBounds(request);
  /** @type {Buffer | undefined} */
  let first;
  for (let at = 0; at < count; at += 1) {
    if (pace && at > 0 && at % pace.batch === 0) await sleep(pace.pauseMs);
    const signal = deadline ?? AbortSignal.timeout(patience);
    const socket = net.connect({ host: "127.0.0.1", port, noDelay: true, signal, allowHalfOpen: Boolean(heldFin || feed) });
    const gone = new Promise((resolve) => socket.once("close", resolve));
    try {
      if (cases[name]?.turnover === "reset") {
        const connection = new Connection(socket, port, signal);
        connection.patience = patience;
        await beforeHead?.(signal);
        const same = await send(connection, name, 1);
        connection.reset();
        await gone;
        await resetRead?.(signal);
        first ??= same;
        if (!same.equals(first)) throw new Error(`${name}: an answer different from the first`);
        continue;
      }
      if (bounds || heldFin || bodySteps || feed || beforeHead) socket.on("error", () => {});
      const stream = upload || feed ? socket[Symbol.asyncIterator]() : undefined;
      const chunks = [];
      let size = 0;
      if (feed && stream) {
        await feedSteps?.head(signal);
        socket.write(request);
        const frame = /** @type {string} */ (cases[name]?.body);
        for (;;) {
          const next = await stream.next();
          if (next.done) throw new Error("feed ended before the opening chunk");
          chunks.push(next.value);
          size += next.value.length;
          if (size > 64 * 1024) throw new Error("feed opening exceeds 64 KiB");
          const bytes = Buffer.concat(chunks, size);
          const head = bytes.indexOf("\r\n\r\n");
          if (head < 0 || size < head + 4 + frame.length) continue;
          const { why } = recorded(name, bytes, cases[name], { live: true });
          if (why) throw new Error(why);
          break;
        }
        await feedSteps?.waiting(signal, size);
        if (socket.errored || socket.readableEnded || socket.destroyed) throw new Error("feed closed before FIN");
        socket.end();
      } else if (upload && stream) {
        if (beforeHead) await beforeHead(signal);
        if (bodySteps) await bodySteps.wait("head", signal);
        socket.write(upload.head);
        const continued = await expectContinue(stream);
        chunks.push(continued);
        size += continued.length;
        if (bodySteps) await bodySteps.wait("byte", signal);
        socket.write(upload.first);
        if (bodySteps) await bodySteps.wait("reset", signal);
        else if (firstRead) await firstRead(socket);
        else await waitForSocketRead(socket, patience, signal);
        if (socket.errored) throw socket.errored;
        if ("tail" in upload) socket.write(upload.tail);
        else {
          if (socket.readableEnded || socket.readableLength || socket.destroyed) throw new Error(`${name}: the peer answered or closed before the reset`);
          socket.resetAndDestroy();
        }
      } else if (bounds) {
        // The read witness checks the head was consumed before the rest is sent, not just written first.
        await once(socket, "connect");
        socket.write(request.subarray(0, bounds.head));
        if (headRead) await headRead(socket);
        else await waitForSocketRead(socket, patience, signal);
        if (socket.errored) throw socket.errored;
        socket.write(request.subarray(bounds.head));
      } else if (quiet || replyAfterFin || closingDrain || stalledOffer) socket.end(request);
      else socket.write(request);
      if (heldFin) {
        await heldFin.waiting(signal);
        if (socket.errored) throw socket.errored;
        socket.end();
      }
      if (!bodyReset) for await (const chunk of stream ?? socket) {
        size += chunk.length;
        if (size > 64 * 1024) throw new Error(`${name}: answer exceeds 64 KiB`);
        chunks.push(chunk);
      }
      if (await gone) throw new Error(`${name}: the probe connection did not close cleanly`);
      await heldFin?.drained(signal);
      await feedSteps?.drained(signal);
      if (bodySteps) await bodySteps.wait("closed", signal);
      const answer = Buffer.concat(chunks, size);
      const { why, bytes: same } = check(name, answer);
      if (why) throw new Error(`${name}: ${why}\n${answer.subarray(0, 400).latin1Slice()}`);
      first ??= same;
      if (!same.equals(first)) throw new Error(`${name}: an answer different from the first`);
    } catch (error) {
      if ((/** @type {Error} */ (error)).name === "AbortError") throw new Error(`${name}: the probe did not close within ${patience / 1000} s`);
      throw error;
    } finally {
      socket.destroy();
    }
  }
  return /** @type {Buffer} */ (first);
}

/**
 * The window of a case's counted requests: the probe under callgrind answers any uncounted first
 * request, `WARM` requests, then `COUNTED` more, with a dump before them and one after. Kept cases
 * use one socket (`depth` requests at a time); turnover cases count a socket's full life for each
 * request. Each dump writes what each thread ran since the last, a file a thread, so the second
 * holds those requests, but not the probe's start or shutdown.
 *
 * Resolves to the second dump of callgrind's thread 1, the probe's first thread, which is the
 * one its runtime serves on (`profile`, written without name compression: allocations.mjs reads
 * it), the instructions it holds (`serving`), what the other threads ran in the window together
 * (`others`, and how many `threads`), and how long the window lasted (`seconds`, from the first
 * dump asked for to the second written). Turnover cases return `otherProfiles` and prove both
 * dumps with `watchFrees`. Only turnover allocation counts pace the counted connections and
 * return that `pace`. Fails when the first thread did not serve, when the turnover sweep missed
 * a boundary, or on a kept connection when the other threads exceed the tick allowance.
 * @param {string} binary @param {string} name
 * @param {{ cpu: string, port: number, depth: number, scratch: string, allocations?: boolean, requestedBytes?: boolean, strict?: boolean, expected?: Parameters<typeof unexpected>[2] }} how `scratch`: a directory for the dumps
 */
export async function counted(binary, name, { cpu, port, depth, scratch, allocations = false, requestedBytes = false, strict, expected }) {
  const directory = mkdtempSync(join(scratch, "run-"));
  const out = join(directory, "callgrind");
  const options = ["--separate-threads=yes", "--compress-strings=no", "--compress-pos=no"];
  const { configuration, hosts, own, accessLog, turnover, afterPost, parkedFin, quiet, replyAfterFin, discardUpload, closingDrain, bodyReset, stalledOffer, wideCache, request } = /** @type {typeof cases[string]} */ (cases[name]);
  const fin = quiet || replyAfterFin;
  const watchClose = parkedFin ? "parked" : Boolean(afterPost && own);
  if (turnover && depth !== 1) throw new Error(`${name} sends one request per connection`);
  const pace = turnover && allocations ? TURNOVER_ALLOCATION_PACE : undefined;
  const split = cases[name]?.split;
  const trace = join(directory, "syscalls");
  const headReset = turnover === "reset";
  let headResets = 0;
  const feed = configuration === "idle-feed";
  const traced = feed || split || afterPost || parkedFin || headReset || fin || discardUpload || closingDrain || bodyReset || stalledOffer;
  if (traced) options.push("--trace-syscalls=yes", `--log-file=${trace}`);
  const byteFile = requestedBytes ? join(directory, "requested-bytes") : undefined;
  /** @type {(number[] | null)[] | undefined} */
  const cuts = byteFile ? [] : undefined;
  const probe = await start(binary, configuration, { cpu, port, hosts, own, strict, accessLog, byteFile, callgrind: { out, options, noPageDecay: bodyReset || headReset, wideCache } });
  /** The files of a dump, one a thread: `callgrind.<part>-<thread>`. */
  const written = (/** @type {number} */ part) => readdirSync(directory).filter((file) => new RegExp(`^callgrind\\.${part}-\\d+$`).test(file));
  const read = (/** @type {string} */ file) => readFileSync(join(directory, file), "latin1");
  const otherProfiles = (/** @type {number} */ part) => written(part).filter((file) => file !== `callgrind.${part}-01`).map(read);
  // callgrind_control exits 0 whether or not it reached the process: a dump is known by its files.
  const profileDump = (/** @type {number} */ part) => {
    const args = ["-d", String(probe.pid)];
    const [command, argv] = byteFile ? byteChild("callgrind_control", args) : ["callgrind_control", args];
    execFileSync(command, argv, { stdio: "ignore" });
    if (written(part).length === 0) throw new Error(`callgrind_control did not make the probe write dump ${part}`);
  };
  const dump = byteFile && cuts ? (/** @type {number} */ part) => {
    cuts.push(requestedSnapshot(readFileSync(byteFile)));
    profileDump(part);
    cuts.push(requestedSnapshot(readFileSync(byteFile)));
  } : profileDump;
  let answer;
  let seconds = 0;
  const resetTrace = { warmBefore: 0, warmAfter: 0, before: 0, after: 0 };
  let reads;
  const uploadPlan = discardUpload ? discardPlan(port) : undefined;
  const task = uploadPlan && !allocations;
  /** @type {ReturnType<typeof followBodyResets> | undefined} */
  let bodySteps;
  /** @type {ReturnType<typeof followFeeds> | undefined} */
  let feedSteps;
  try {
    if (feed) feedSteps = followFeeds(trace, request(port).length);
    bodySteps = bodyReset ? followBodyResets(trace, { ...resetPlan(port), connections: WARM + COUNTED }) : undefined;
    const observed = split || afterPost || parkedFin || headReset || uploadPlan
      ? followReads(trace, Boolean(afterPost || parkedFin || headReset || uploadPlan), task ? "upload" : headReset ? "reset" : watchClose) : undefined;
    let heads = 0;
    const beforeHead = (task || headReset) && observed ? (/** @type {AbortSignal} */ signal) => observed.beforeHead(++heads, signal) : undefined;
    const resetRead = headReset && observed ? (/** @type {AbortSignal} */ signal) => observed.resetClosed(++headResets, request(port).length, signal) : undefined;
    reads = observed;
    const connection = turnover ? undefined : await connect(name, port);
    const bounds = afterPost && postReadBounds(request(port));
    let prior = 0;
    const headRead = bounds && observed ? async () => {
      await observed.through(prior + bounds.head, 30_000);
      prior += bounds.end;
    } : undefined;
    let closeAt = 0;
    const heldFin = watchClose && observed ? {
      waiting: (/** @type {AbortSignal} */ signal) => observed.waitingForFin(++closeAt, signal),
      drained: (/** @type {AbortSignal} */ signal) => observed.drained(closeAt, signal),
    } : undefined;
    const firstRead = uploadPlan && observed ? async () => {
      const { head, first, tail } = uploadPlan;
      await observed.through(prior + head + first, 30_000);
      prior += head + first + tail;
    } : undefined;
    /** @type {typeof recorded | undefined} */
    const check = expected && ((caseName, answer) => recorded(caseName, answer, expected));
    const requests = (/** @type {number} */ count, /** @type {typeof TURNOVER_ALLOCATION_PACE | undefined} */ pace = undefined) =>
      connection ? send(connection, name, count, depth, reads, expected)
        : sendEach(name, port, count, undefined, { check, pace, feedSteps, headRead, beforeHead, firstRead, heldFin, resetRead, bodySteps });
    await requests(WARM);
    const warmed = performance.now();
    if (turnover) await sleep(TURNOVER_SETTLE_MS);
    const began = performance.now();
    if (bodySteps) resetTrace.warmBefore = bodySteps.cut(warmDumpStart);
    dump(1);
    if (bodySteps) resetTrace.warmAfter = bodySteps.cut(warmDumpEnd);
    // A kept connection that waited past the mark through the dump would count making its buffers.
    if (connection) keptWarm((performance.now() - warmed) / 1000);
    answer = await requests(COUNTED, pace);
    if (turnover) await sleep(TURNOVER_SETTLE_MS);
    if (bodyReset) resetTrace.before = statSync(trace).size;
    dump(2);
    if (bodyReset) resetTrace.after = statSync(trace).size;
    seconds = (performance.now() - began) / 1000;
    await connection?.finishAnswers();
  } finally {
    feedSteps?.close();
    bodySteps?.close();
    reads?.close();
    await probe.stop();
  }
  let postReads, refusalClose;
  let feedClose;
  let finReply;
  let discardReads;
  let drainReads;
  let resetReads;
  let offerReads;
  if (bodyReset) {
    resetReads = { case: name, port, ...await checkBodyResetTrace(trace, resetTrace, { ...resetPlan(port), connections: WARM + COUNTED }) };
  } else if (headReset) {
    resetReads = { case: name, port, ...await checkResetOwnFile(trace, { ...resetOwnPlan(port), connections: WARM + COUNTED }) };
  } else if (traced && !headReset) {
    const bytes = request(port);
    const lines = createInterface({ input: createReadStream(trace), crlfDelay: Infinity });
    if (afterPost) postReads = { case: name, port, ...await checkPostReads(lines, { ...postReadBounds(bytes), connections: WARM + COUNTED, heldFin: Boolean(watchClose) }) };
    else if (parkedFin) refusalClose = { case: name, port, ...await checkRefusalClose(lines, { end: bytes.length, connections: WARM + COUNTED }) };
    else if (feed) {
      const wire = await checkFeedClose(lines, bytes.length, WARM + COUNTED);
      const released = { warm: feedReleases(read("callgrind.1-01")), counted: feedReleases(read("callgrind.2-01")) };
      if (released.warm !== WARM || released.counted !== COUNTED) throw new Error("expected one feed release per connection");
      feedClose = { case: name, port, ...wire, released };
    }
    else if (fin) {
      const wire = await checkFinReplies(lines, { requestBytes: bytes.length, connections: WARM + COUNTED });
      const bound = { warm: quietCalls(read("callgrind.1-01")), counted: quietCalls(read("callgrind.2-01")) };
      if (!witnessedQuiet(bound.warm, WARM, Boolean(quiet)) || !witnessedQuiet(bound.counted, COUNTED, Boolean(quiet))) {
        throw new Error(`${name}: unexpected quiet-bound calls (armed/fired): ${bound.warm.armed}/${bound.warm.fired} warm, ${bound.counted.armed}/${bound.counted.fired} counted`);
      }
      finReply = { case: name, port, ...wire, bound };
    }
    else if (uploadPlan) {
      const wire = await checkDiscardReads(lines, { ...uploadPlan, connections: WARM + COUNTED }, task);
      discardReads = { case: name, port, ...wire, ...(task && {
        sequence: DISCARD_SEQUENCE,
        warm: discardTask(read("callgrind.1-01"), WARM),
        counted: discardTask(read("callgrind.2-01"), COUNTED),
      }) };
    }
    else if (closingDrain) drainReads = { case: name, port, ...await checkClosingDrains(lines, { ...closingDrainPlan(port), connections: WARM + COUNTED }) };
    else if (stalledOffer) {
      const writes = await checkOfferWrites(lines, { requestBytes: bytes.length, connections: WARM + COUNTED });
      const offers = { warm: offerCalls(read("callgrind.1-01")), counted: offerCalls(read("callgrind.2-01")) };
      if (offers.warm !== WARM || offers.counted !== COUNTED) throw new Error(`${name}: expected one offer per connection, saw ${offers.warm}/${WARM} warm and ${offers.counted}/${COUNTED} counted`);
      offerReads = { case: name, port, ...writes, replies: OFFER_REPLIES, offers };
    }
    else await checkSplitReads(lines, [...splitCuts(bytes.length), bytes.length], WARM + COUNTED);
  }
  const first = "callgrind.2-01";
  const rest = otherProfiles(2);
  // A thread that ran nothing in the window may have no file: that is none of its instructions.
  const profile = existsSync(join(directory, first)) ? read(first) : "totals: 0\n";
  const window = { serving: instructions(profile), others: rest.reduce((sum, other) => sum + instructions(other), 0), threads: rest.length, seconds };
  alone(window, depth, Boolean(turnover));
  const watchProfiles = turnover ? { warm: otherProfiles(1).map(watchProfile), counted: rest.map(watchProfile) } : undefined;
  const watchFrees = watchProfiles && verifyWatchFrees(watchProfiles);
  return { profile, otherProfiles: turnover || (allocations && name.startsWith("static-")) ? rest : [], ...window, ...(cuts && { cuts, answer }), watchFrees, watchProfiles, pace, postReads, refusalClose, feedClose, finReply, discardReads, drainReads, resetReads, offerReads };
}

/** @param {{ warm: ReturnType<typeof watchProfile>[], counted: ReturnType<typeof watchProfile>[] }} profiles */
function verifyWatchFrees(profiles) {
  const proof = watchSweep(profiles, COUNTED);
  if (!proof?.valid) {
    const seen = (/** @type {typeof profiles.warm} */ dump) => `${dump.reduce((sum, thread) => sum + thread.watch, 0)} (profiles: ${dump.filter((thread) => thread.watch > 0).length})`;
    const threads = proof ? `matched thread IDs: warm-up ${proof.warm.matches === 1 ? proof.warm.thread : "not one"}, counted ${proof.counted.matches === 1 ? proof.counted.thread : "not one"}; expected the same thread` : "invalid non-serving profile evidence";
    throw new Error(`not a count: matching clock frees: warm-up ${seen(profiles.warm)}, expected ${WARM} (profiles: 1); counted ${seen(profiles.counted)}, expected ${COUNTED} (profiles: 1); ${threads}`);
  }
  return { warm: proof.warm.watch, counted: proof.counted.watch };
}
