// What run.test.mjs runs in place of the probe, of valgrind running it and of callgrind_control:
// a server that answers the kit's requests as the probe does and writes dumps that say what it
// was asked to do since the dump before, so a test can tell which dump a count read and what
// was in its window. Nothing here counts anything.
//
//   node stand-in.mjs [valgrind's options] [<binary>] <port> <configuration>   the probe, or valgrind running it
//   node stand-in.mjs control -d <pid>                                         callgrind_control
//
// Both keep their notes in the directory $STAND_IN: `started.json` (the options, the
// allocator's settings, `HOSTS`, `PROBE_OWN_HTTP1` and `PROBE_ACCESS_LOG` the server was last
// started with), `control-<pid>` (the port a dump is asked for on), `controls` (how often the
// control was run) and `parts.json` (what each dump of
// the last server held). A dump is callgrind's in name and shape: with `--separate-threads=yes`
// a file a thread, `<out>.<part>-01` and `-02`, and `<out>-01` and `-02` when the server is
// stopped. The thread that serves "ran" 1,000 instructions a request and 600 more, a hundred
// million for a connection opened and ten million for one closed; the other thread ran what the
// clock runs in a tick. In the switch configuration a separate sweep timer forgets closed
// connections, doing work and freeing one watch per connection.
//
// The server's resident memory is what it writes in `$STAND_IN/proc/<pid>/status`, which
// run.test.mjs has idle.mjs read in place of /proc (stand-in-status.mjs): 10,240 kB and a 4 kB
// page each connection it has closed left behind, and two pages more for each connection open and
// one for each request answered on it.
//
// What a test can ask for, each by a variable:
//   STAND_IN_THREAD=2            the second thread serves, the first runs nothing
//   STAND_IN_OTHERS=<n>          what the thread that does not serve ran in each part (243)
//   STAND_IN_THIRD=<n>           a third thread ran n in each part, in a file of its own (`-03`)
//   STAND_IN_FEWER_MALLOCS=1     a part holds one call to malloc fewer than its requests (16 each)
//   STAND_IN_NOT_FOUND_FROM=<n>  the server's nth request and those after it are answered 404
//   STAND_IN_FIXED_JSON=1        the screen ignores Accept, even for the document control
//   STAND_IN_DEAF_AFTER=<n>      after its nth run the control exits 0 and asks for nothing
//   STAND_IN_NO_OWN=1            started with PROBE_OWN_HTTP1, it refuses as a probe built without
//                                the switch does, and serves nothing
//   STAND_IN_READY_MODE         announce this mode instead, or omit it with `legacy`
//   STAND_IN_REFUSES_OFF=1       refuse even if the switch was not asked for
//   STAND_IN_REFUSAL, STAND_IN_EXIT: replace the refusal line or its status
//   STAND_IN_CLOSE_ON_SWEEP=<n>  close one held connection before replying to the nth sweep
//   STAND_IN_SWEEP_LOG=1         emit ordinary stdout lines before the allocator reply
//   STAND_IN_BAD_SWEEP=<n>        write an invalid observer frame before the nth valid reply
//   STAND_IN_SWEEP_FRAME         split, eof, cr, missing, or oversized final observer reply
//   STAND_IN_DELAY_WATCHES       hold warm or counted watches past their dump
//   STAND_IN_WATCH_PROFILE       short warm, split, unrelated thread, clock lookalike, or moved
//   STAND_IN_GROWS_ONCE=<probe>  add one serving realloc in this probe name's first counted dump
//   STAND_IN_GROWS=<probe>       add it in every counted dump for this probe name
//   STAND_IN_OTHER_MALLOCS=<n>   add n clock-thread allocations in the counted dump
//   STAND_IN_REQUIRE_PACE=<n>    withhold the counted dump without a pause after each n connections
//   STAND_IN_BAD_TURNOVER=1      give the switch or close request a wrong answer
//   STAND_IN_HUNG_TURNOVER       startup, eof, or stop: where a turnover capture stalls
//   STAND_IN_STALLS              append a line to this file as a turnover capture stalls there
//   STAND_IN_CAPTURE_LOG         append the configurations and modes started to this file
//   STAND_IN_OPTIONS            serve the OPTIONS * 204; trailing adds bytes and stall waits on EOF
//   STAND_IN_OPTIONS_FIN        in stall mode, record reply count at the client's FIN, and a client still there 20 s later
//   STAND_IN_CONNECT            old or current response for the release turnover control
//   STAND_IN_BODY_RESET=1       serve the incomplete upload and synthesize its syscall trace
//   STAND_IN_MISSING_RESET=<n>  drop connection n's reset read from the synthesized reset-own trace
import { once } from "node:events";
import { appendFileSync, closeSync, existsSync, mkdirSync, openSync, readFileSync, renameSync, writeFileSync, writeSync } from "node:fs";
import net from "node:net";
import { basename, dirname, join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { CONTINUE, resetUpload, VALUE_RECORDS } from "./requests.mjs";
import { answer } from "./test-answer.mjs";

const state = process.env.STAND_IN;
if (!state) throw new Error("STAND_IN names no directory");
const argv = process.argv.slice(2);

if (argv[0] === "control") {
  const controls = join(state, "controls");
  const run = (existsSync(controls) ? Number(readFileSync(controls, "utf8")) : 0) + 1;
  writeFileSync(controls, String(run));
  if (run > Number(process.env.STAND_IN_DEAF_AFTER ?? Infinity)) process.exit(0);
  const pid = argv[argv.indexOf("-d") + 1];
  const socket = net.connect(Number(readFileSync(join(state, `control-${pid}`), "utf8")), "127.0.0.1");
  socket.end("dump\n");
  socket.resume();
  socket.on("close", () => process.exit(0));
} else {
  serve();
}

/** @param {net.Socket} socket @param {string} trace @param {number} port @param {boolean} next @param {() => void} closed */
function bodyResetSocket(socket, trace, port, next, closed) {
  const { head, first } = resetUpload(port);
  const row = (/** @type {number} */ nr, /** @type {string} */ call, /** @type {string} */ args, result = "Success(0)") =>
    `SYSCALL[7,1](${nr}) sys_${call} ( ${args} ) [sync] --> ${result}`;
  const log = (/** @type {string[]} */ rows) => appendFileSync(trace, rows.join("\n") + "\n");
  const recv = (/** @type {string} */ result) => row(45, "recvfrom", "4, 0x10, 4096, 0, 0x0, 0x0", result);
  const clocks = (/** @type {number} */ n) => Array(n).fill(row(228, "clock_gettime", "1, 0x10"));
  const poll = "SYSCALL[7,1](232) sys_epoll_wait ( 6, 0x10, 1024, -1 ) --> [async] ...";
  const wake = "SYSCALL[7,1](232) ... [async] --> Success(0x1)";
  const accept = (/** @type {string} */ result) => row(288, "accept4", "3, 0x10, 0x20, 526336", result);
  log([...(next ? [wake, ...clocks(2)] : []), accept("Success(0x4)"),
    row(233, "epoll_ctl", "5, EPOLL_CTL_DEL, 4, 0x10"), row(54, "setsockopt", "4, 6, 1, 0x10, 4"),
    accept("Failure(0xb)"), recv("Failure(0xb)"), ...clocks(1), poll, wake, ...clocks(3), poll]);

  let stage = 0, buffered = Buffer.alloc(0), reset = false;
  socket.on("data", (chunk) => {
    const expected = stage === 0 ? head : first;
    buffered = Buffer.concat([buffered, chunk]);
    if (buffered.length < expected.length) return;
    if (stage >= 2 || !buffered.equals(expected)) throw new Error("unexpected body-reset fixture bytes");
    buffered = Buffer.alloc(0);
    if (stage++ === 0) {
      log([wake, ...clocks(2), recv(`Success(${head.length})`), ...clocks(1), row(1, "write", "8, 0x10, 8", "Success(8)"),
        row(44, "sendto", `4, 0x10, ${CONTINUE.length}, 16384, 0x0, 0`, `Success(${CONTINUE.length})`),
        ...clocks(2), poll, wake, ...clocks(4), poll]);
      socket.write(CONTINUE);
    } else {
      log([wake, ...clocks(2), recv(`Success(${first.length})`), ...clocks(2), poll]);
    }
  });
  socket.on("error", error => { reset = error.code === "ECONNRESET"; });
  socket.on("close", () => {
    if (stage !== 2 || !reset) return;
    closed();
    log([wake, ...clocks(2), recv("Failure(0x68)"), row(48, "shutdown", "4, 1", "Failure(0x6b)"),
      row(233, "epoll_ctl", "5, EPOLL_CTL_MOD, 4, 0x0"), row(3, "close", "4"), ...clocks(1), poll]);
  });
}

function serve() {
  const options = argv.filter((arg) => arg.startsWith("--"));
  const rest = argv.filter((arg) => !arg.startsWith("--"));
  const [port, configuration] = /** @type {[string, string]} */ (rest.slice(-2));
  const out = options.find((option) => option.startsWith("--callgrind-out-file="))?.slice("--callgrind-out-file=".length);
  const bodyReset = process.env.STAND_IN_BODY_RESET === "1";
  if (bodyReset) setTimeout(() => process.exit(1), 30_000).unref();
  // The wire client still sends its RST. Omit just the selected receive from the stand-in's syscall log.
  const trace = (bodyReset || process.env.STAND_IN_MISSING_RESET) && options.find((arg) => arg.startsWith("--log-file="))?.slice("--log-file=".length);
  if (trace) writeFileSync(trace, "");
  const hang = configuration === "switch" && process.env.STAND_IN_HUNG_TURNOVER;
  const stalled = () => {
    if (process.env.STAND_IN_STALLS) appendFileSync(process.env.STAND_IN_STALLS, `${hang}\n`);
  };
  const byteFile = process.env.PROBE_REQUESTED_BYTES;
  const worker = byteFile && configuration === "static" ? 1 : 0;
  const connectAnswer = configuration === "api" && process.env.STAND_IN_CONNECT;
  if (process.env.STAND_IN_CAPTURE_LOG) appendFileSync(process.env.STAND_IN_CAPTURE_LOG, `${configuration} ${process.env.PROBE_OWN_HTTP1 ? "on" : "off"}\n`);
  writeFileSync(
    join(/** @type {string} */ (state), "started.json"),
    JSON.stringify({ options, binary: rest.length === 3 ? rest[0] : null, port, configuration, LD_PRELOAD: process.env.LD_PRELOAD, MALLOC_CONF: process.env.MALLOC_CONF, PROBE_ALLOCATOR: process.env.PROBE_ALLOCATOR, HOSTS: process.env.HOSTS ?? null, PROBE_OWN_HTTP1: process.env.PROBE_OWN_HTTP1 ?? null, PROBE_ACCESS_LOG: process.env.PROBE_ACCESS_LOG ?? null, PROBE_IDLE_MEMORY: process.env.PROBE_IDLE_MEMORY ?? null, byteObserver: Boolean(byteFile) }),
  );
  if (byteFile && process.env.STAND_IN_REFUSE_BYTE_PROBE) process.exit(1);
  // Kept open and written in place, as the probe maps its own. A write that empties the file first
  // can wait for the disk: 1,240 of them ran past the window's 15 s deadline on a busy one.
  const byteCounters = byteFile ? openSync(byteFile, "w") : undefined;
  // As the probe built without its own-http1 feature refuses the switch. It does not
  // recognize the feature-gated fin-reply mode at all.
  if (process.env.STAND_IN_NO_OWN && configuration === "fin-reply") {
    process.stderr.write("usage: no fin-reply mode in this probe\n");
    process.exit(1);
  }
  if (process.env.STAND_IN_NO_OWN && (process.env.PROBE_OWN_HTTP1 !== undefined || process.env.STAND_IN_REFUSES_OFF)) {
    process.stderr.write(`${process.env.STAND_IN_REFUSAL ?? "NO own_http1: this probe was built without the own-http1 feature, as against a Corten that has no App::own_http1"}\n`);
    process.exit(Number(process.env.STAND_IN_EXIT ?? "1"));
  }
  /** @type {Record<string, Record<string, string>>} */
  const bodies = { api: { "GET /baseline11?a=1&b=2": "3", "POST /baseline11?a=1&b=2": "23", "GET /unstaged11?a=1&b=2": "3", "GET /pipeline": "ok" }, "api-hsts": { "GET /unstaged11?a=1&b=2": "3", "GET /pipeline": "ok" }, "planned-text": { "GET /baseline11?a=1&b=2": "3" }, pages: { "GET /text": "ok" }, "error-pages": { "GET /failure": "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>Error</title></head><body><main><p>error</p></main></body></html>", "GET /private-failure": "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>Error</title></head><body><main><p>error</p></main></body></html>", "GET /relayed-failure": "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>Error</title></head><body><main><p>error</p></main></body></html>" } };
  const notFoundFrom = Number(process.env.STAND_IN_NOT_FOUND_FROM ?? Infinity);

  const fresh = () => ({ requests: 0, opened: 0, closed: 0, mostInARead: 0 });
  let part = fresh();
  /** @type {ReturnType<typeof fresh>[]} */
  const parts = [];
  /** Milliseconds from the last answer to each explicit dump. @type {number[]} */
  const waits = [];
  let lastAnswer = 0;
  const batch = Number(process.env.STAND_IN_REQUIRE_PACE);
  let missingPause = false;
  let pending = 0;
  let forgotten = 0;
  if (out && (configuration === "switch" || connectAnswer || trace)) {
    setInterval(() => {
      const delay = process.env.STAND_IN_DELAY_WATCHES;
      if (delay && delay === ["warm", "counted"][parts.length]) return;
      forgotten += pending;
      pending = 0;
    }, 100).unref();
  }
  /** Writes what was done since the last dump: a part's files, or the files of the server's end. */
  function dump(end = false) {
    const n = parts.length + 1;
    if (!end && n === 2 && missingPause) return;
    const named = end ? "" : `.${n}`;
    const serving = part.requests * 1000 + 600 + part.opened * 100_000_000 + part.closed * 10_000_000;
    const wait = performance.now() - lastAnswer;
    if (!end) waits.push(wait);
    const others = Number(process.env.STAND_IN_OTHERS ?? 243) + forgotten * 100;
    const mallocs = process.env.STAND_IN_FEWER_MALLOCS ? part.requests - 1 : part.requests * 16;
    // Without --compress-strings=no callgrind names a function by a number after its first use.
    const malloc = options.includes("--compress-strings=no") ? "malloc" : "(7)";
    const call = (/** @type {string} */ name, /** @type {number} */ count) =>
      count > 0 ? `cob=/usr/lib/libjemalloc.so.2\ncfn=${name}\ncalls=${count} 0\n1 ${count}\n` : "";
    const watch = process.env.STAND_IN_WATCH_PROFILE;
    const grew = join(/** @type {string} */ (state), "grew");
    const probe = basename(rest[0] ?? "");
    const growth = !end && n === 2 && (process.env.STAND_IN_GROWS === probe ||
      (process.env.STAND_IN_GROWS_ONCE === probe && !existsSync(grew)));
    if (growth) writeFileSync(grew, "1");
    const otherMallocs = n === 2 && process.env.STAND_IN_OTHER_MALLOCS !== undefined
      ? Number(process.env.STAND_IN_OTHER_MALLOCS) : worker * part.requests;
    const profile = (/** @type {number} */ thread, /** @type {number} */ total, /** @type {number} */ allocations, frees = 0) =>
      `# callgrind format\nversion: 1\ncreator: stand-in\npart: ${n}\nthread: ${thread}\nevents: Ir\nsummary: ${total}\n\nob=/stand-in/probe\nfn=serve\n` +
      call(malloc, allocations) + (thread === 1 && growth ? call("realloc", 1) : "") +
      (thread === 2 && configuration === "switch" && n === 1 ? call("free", 4) : "") +
      (thread === 3 && n === 2 && watch === "unrelated thread" ? call("free", 7) : "") +
      (frees > 0 ? `\nfn=std::sys::backtrace::__rust_begin_short_backtrace::<<corten::watch::Clock>::start::{closure#1}, ()>\n` + call("free", frees) : "") +
      (thread === 2 && n === 2 && watch === "clock lookalike" ? `\nfn=<corten::watch::Clock>::tick\n${call("free", 1)}` : "") +
      `\ntotals: ${total}\n`;
    const serves = Number(process.env.STAND_IN_THREAD ?? 1);
    if (out && options.includes("--separate-threads=yes")) {
      const split = watch === "split" && n === 2 ? Math.floor(forgotten / 2) : 0;
      const short = watch === "short warm" && n === 1 ? 1 : 0;
      writeFileSync(`${out}${named}-01`, serves === 1 ? profile(1, serving, mallocs) : profile(1, 0, 0));
      const clock = watch === "moved" && n === 2 ? 3 : 2;
      writeFileSync(`${out}${named}-0${clock}`, serves === 2 ? profile(2, serving, mallocs) : profile(clock, others, otherMallocs, forgotten - split - short));
      if (process.env.STAND_IN_THIRD) writeFileSync(`${out}${named}-03`, profile(3, Number(process.env.STAND_IN_THIRD), forgotten, split));
    } else if (out) {
      writeFileSync(`${out}${named}`, profile(1, serving + others, mallocs));
    }
    parts.push(part);
    part = fresh();
    forgotten = 0;
    writeFileSync(join(/** @type {string} */ (state), "parts.json"), JSON.stringify(parts));
    writeFileSync(join(/** @type {string} */ (state), "waits.json"), JSON.stringify(waits));
  }

  let requests = 0;
  const resident = join(/** @type {string} */ (state), "proc", String(process.pid), "status");
  mkdirSync(dirname(resident), { recursive: true });
  let pages = 0;
  /**
   * Writes the resident memory with `more` pages, whole: idle.mjs never reads half a status. Only
   * a probe not under callgrind writes it, as idle.mjs runs one; a count never reads it.
   * @param {number} more
   */
  const hold = (more) => {
    pages += more;
    if (out !== undefined) return;
    writeFileSync(`${resident}.next`, `Name:\tstand-in\nVmRSS:\t${10_240 + 4 * pages} kB\n`);
    renameSync(`${resident}.next`, resident);
  };
  hold(0);
  /** Each connection's request heads, in the order the connections were accepted. @type {string[][]} */
  const connections = [];
  /** @type {Set<net.Socket>} */
  const sockets = new Set();
  const server = net.createServer({ allowHalfOpen: true }, (socket) => {
    part.opened += 1;
    sockets.add(socket);
    const serial = connections.length + 1;
    // What this connection holds until it is closed, and the page it leaves behind once it is.
    let held = 2;
    hold(held);
    const release = () => {
      if (held === 0) return;
      hold(1 - held);
      held = 0;
    };
    const seen = /** @type {string[]} */ ([]);
    connections.push(seen);
    if (bodyReset && trace) {
      bodyResetSocket(socket, trace, Number(port), serial > 1, () => {
        lastAnswer = performance.now();
        part.requests++;
        part.mostInARead = 1;
        part.closed++;
        pending++;
        sockets.delete(socket);
        release();
      });
      return;
    }
    if (trace) {
      // reset-own's driver holds each request until the serving thread's second blocked
      // epoll_wait after a would-block read, so the trace parks the way the probe does.
      const poll = "SYSCALL[7,1](232) sys_epoll_wait ( 6, 0x10, 1024, -1 ) --> [async] ...";
      appendFileSync(trace, ["SYSCALL[7,1](288) sys_accept4 ( 3, 0x10, 0x20, 526336 ) [sync] --> Success(0x4)",
        "SYSCALL[7,1](45) sys_recvfrom ( 4, 0x10, 2560, 0, 0x0, 0x0 ) [sync] --> Failure(0xb)",
        poll, "SYSCALL[7,1](232) ... [async] --> Success(0x1)", poll, ""].join("\n"));
    }
    let options = 0;
    let unread = "";
    socket.on("data", (chunk) => {
      if (trace) appendFileSync(trace, `SYSCALL[7,1](45) sys_recvfrom ( 4, 0x10, ${chunk.length}, 0, 0x0, 0x0 ) [sync] --> Success(${chunk.length})\n`);
      unread += chunk.latin1Slice();
      const heads = [];
      for (;;) {
        const end = unread.indexOf("\r\n\r\n");
        if (end < 0) break;
        const head = unread.slice(0, end);
        const length = Number(/^content-length:[ \t]*(\d+)\r?$/im.exec(head)?.[1] ?? 0);
        const next = end + 4 + length;
        if (unread.length < next) break;
        heads.push(head);
        unread = unread.slice(next);
      }
      part.mostInARead = Math.max(part.mostInARead, heads.length);
      for (const head of heads) {
        seen.push(head);
        const answered = performance.now();
        if (parts.length === 1 && part.requests > 0 && part.requests % batch === 0 && answered - lastAnswer < 1200) missingPause = true;
        part.requests += 1;
        requests += 1;
        if (byteCounters !== undefined) {
          const counters = [16, 96, 128, worker, 16 * worker, 32 * worker, 0];
          const bytes = Buffer.from(BigUint64Array.from(counters, n => BigInt(n * requests)).buffer);
          // A short write would leave the last request's counters after the new ones.
          if (writeSync(byteCounters, bytes, 0, bytes.length, 0) !== bytes.length) throw new Error("short write of the byte counters");
        }
        lastAnswer = answered;
        const first = /** @type {string} */ (head.split("\r\n")[0]);
        const http10 = first.endsWith(" HTTP/1.0");
        const line = first.replace(/ HTTP\/1\.[01]$/, "");
        if (configuration === "static" && line === "GET /assets/000000000000/track.vtt") {
          socket.write(answer(head.includes('If-Match: "stale"') ? "static-stale-range" : "static-range"));
          continue;
        }
        if (line.startsWith("CONNECT ") && connectAnswer) {
          const old = connectAnswer === "old";
          const status = old ? "404 Not Found" : "501 Not Implemented";
          const body = old ? '{"title":"Not Found","status":404}' : "Not implemented.";
          const type = old ? "content-type: application/problem+json\r\n" : "";
          part.closed += 1;
          pending += 1;
          release();
          socket.end(`HTTP/1.1 ${status}\r\n${type}content-length: ${body.length}\r\nconnection: close\r\n\r\n${body}`, "latin1");
          return;
        }
        if (configuration === "api" && line === "OPTIONS *" && process.env.STAND_IN_OPTIONS) {
          options += 1;
          socket.write("HTTP/1.1 204 No Content\r\nallow: GET,HEAD,POST,OPTIONS\r\n\r\n", "latin1");
          continue;
        }
        if (configuration === "switch" && line === "GET /socket") {
          const date = `date: ${new Date().toUTCString()}\r\n`;
          const response = head.split("\r\n").includes("Upgrade: websocket")
            ? `HTTP/1.1 101 Switching Protocols\r\nconnection: upgrade\r\nupgrade: websocket\r\nsec-websocket-accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n${date}\r\n\x88\x00`
            : `HTTP/1.1 200 OK\r\nconnection: close\r\ncontent-length: 2\r\n${date}\r\nok`;
          if (hang === "eof") {
            socket.write(response, "latin1");
            stalled();
            return;
          }
          part.closed += 1;
          pending += 1;
          release();
          socket.end(process.env.STAND_IN_BAD_TURNOVER ? "HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\n\r\n" : response, "latin1");
          return;
        }
        let body = bodies[configuration]?.[line];
        if (configuration === "api" && line === `POST http://localhost:${port}/baseline11?a=1&b=2`) body = "23";
        let type = "";
        let found = "200 OK";
        let fields = "";
        if (configuration === "api-hsts") fields = "strict-transport-security: max-age=31536000; includeSubDomains\r\n";
        if (configuration === "error-pages") {
          found = "500 Internal Server Error";
          fields = "cache-control: private, no-cache\r\n";
          type = "content-type: text/html; charset=utf-8\r\n";
        }
        if (configuration === "answers") {
          if (line === "GET /json") { body = "42"; type = "content-type: application/json\r\n"; }
          if (line === "GET /media" || line === "GET /media-stream") { body = line === "GET /media" ? "ok" : "st"; type = "content-type: application/octet-stream\r\n"; }
        }
        if (configuration === "json-read" && line === "GET /read/7") {
          body = "7";
          type = "content-type: application/json\r\n";
        }
        if (configuration === "json-read" && line === "POST /read/sum/7") {
          const refused = head.split("\r\n").includes("Origin: https://elsewhere.test");
          body = refused ? '{"title":"Forbidden","status":403,"detail":"Cross-site request refused."}' : "27";
          if (refused) found = "403 Forbidden";
          type = `content-type: application/${refused ? "problem+json" : "json"}\r\n`;
        }
        if (configuration === "json-value" && line === "POST /value/count") {
          body = String(VALUE_RECORDS);
          type = "content-type: application/json\r\n";
        }
        if (configuration === "rebuilt" && line === "GET /rebuilt-json") {
          body = "42";
          type = "content-type: application/json\r\n";
        }
        if (configuration === "response-fields") {
          if (line === "GET /cookie-path") {
            body = "1";
            type = "content-type: application/json\r\n";
            const path = process.env.STAND_IN_COOKIE_PATH === "raw" ? "/caf\xc3\xa9" : "/caf%C3%A9";
            fields = "set-cookie: a=1; Path=" + path + "; SameSite=Lax; HttpOnly; Secure\r\n";
          }
          if (line === "GET /redirect-target") {
            body = "";
            found = "301 Moved Permanently";
            fields = Buffer.from("location: /caf\u00e9?city=Z\u00fcrich\r\n").toString("latin1");
          }
        }
        if (configuration === "screen" && line === "GET /listing") {
          const json = process.env.STAND_IN_FIXED_JSON === "1" || head.split("\r\n").includes("Accept: application/json");
          body = json ? '{"title":"Listing","data":{"name":"Ashen"}}' : "<!DOCTYPE html><html><head><title>Listing</title></head><body><main>Ashen</main></body></html>";
          type = `content-type: ${json ? "application/json" : "text/html; charset=utf-8"}\r\n`;
        }
        if (requests >= notFoundFrom) body = undefined;
        const [status, sent] = body === undefined ? ["404 Not Found", ""] : [found, body];
        const keep = http10 && head.split("\r\n").includes("Connection: keep-alive");
        const response = `HTTP/${http10 ? "1.0" : "1.1"} ${status}\r\n${body === undefined ? "" : fields}${type}${keep ? "connection: keep-alive\r\n" : ""}content-length: ${sent.length}\r\ndate: ${new Date().toUTCString()}\r\n\r\n${sent}`;
        if (http10 && !keep) {
          socket.end(response, "latin1");
          return;
        }
        socket.write(response, "latin1");
        if (held > 0) {
          held += 1;
          hold(1);
        }
      }
    });
    socket.on("end", () => {
      if (held > 0) part.closed += 1;
      release();
      if (options && process.env.STAND_IN_OPTIONS === "stall") {
        if (process.env.STAND_IN_OPTIONS_FIN) writeFileSync(process.env.STAND_IN_OPTIONS_FIN, `${options} replies before FIN\n`);
        setTimeout(() => {
          if (process.env.STAND_IN_OPTIONS_FIN && !socket.destroyed) appendFileSync(process.env.STAND_IN_OPTIONS_FIN, "still there after 20 s\n");
          socket.end();
        }, 20_000).unref();
        return;
      }
      socket.end(options && process.env.STAND_IN_OPTIONS === "trailing" ? "extra" : undefined);
    });
    socket.on("close", () => {
      if (trace) {
        part.closed++;
        pending++;
        if (serial !== Number(process.env.STAND_IN_MISSING_RESET)) appendFileSync(trace, "SYSCALL[7,1](45) sys_recvfrom ( 4, 0x10, 128, 0, 0x0, 0x0 ) [sync] --> Failure(0x68)\n");
        appendFileSync(trace, "SYSCALL[7,1](3) sys_close ( 4 ) [sync] --> Success(0)\n");
      }
      sockets.delete(socket);
      release();
    });
    socket.on("error", () => {});
  });
  const control = net.createServer({ allowHalfOpen: true }, (socket) => {
    socket.on("data", () => {
      dump();
      socket.end("done\n");
    });
    socket.on("error", () => {});
  });
  if (process.env.PROBE_IDLE_MEMORY) {
    let sweeps = 0;
    process.on("SIGUSR1", async () => {
      sweeps += 1;
      if (String(sweeps) === process.env.STAND_IN_CLOSE_ON_SWEEP) {
        const [socket] = sockets;
        if (!socket) throw new Error("no held connection to close during the allocator sweep");
        const closed = once(socket, "close");
        socket.destroy();
        await closed;
      }
      if (process.env.STAND_IN_SWEEP_LOG === "1") {
        process.stdout.write('INFO probe fixture is serving\n{"live":5,"threadNet":0,"active":123,"nanos":0}\n');
        process.stdout.write(`IDLE_ALLOCATOR_LOG ${"x".repeat(64 * 1024)}\n`);
      }
      if (String(sweeps) === process.env.STAND_IN_BAD_SWEEP) {
        process.stdout.write('IDLE_ALLOCATOR {"live":5,"threadNet":0,"active":"123","nanos":246000}\n');
      }
      const open = sockets.size;
      const sample = { live: 50_000 + 123 * open, threadNet: 60_000 - 3 * open, active: 65_536 + 4096 * open, nanos: 246_000 + sweeps };
      const frame = `IDLE_ALLOCATOR ${JSON.stringify(sample)}`;
      switch (sweeps === 3 && process.env.STAND_IN_SWEEP_FRAME) {
        case "split":
          process.stdout.write(frame.slice(0, 5));
          await sleep(25);
          process.stdout.write(frame.slice(5));
          await sleep(25);
          process.stdout.write("\n");
          break;
        case "eof":
          writeSync(1, frame);
          closeSync(1);
          // End the pipe without changing the fixture's file count or closing its connections.
          if (openSync("/dev/null", "w") !== 1) throw new Error("fixture did not replace stdout");
          break;
        case "cr":
          process.stdout.write(`${frame}\r`);
          // The reader's 5 s deadline ends this, however slow the machine; a reader without one
          // would leave the fixture running.
          setTimeout(() => process.exit(1), 60_000).unref();
          break;
        case "missing":
          break;
        case "oversized":
          process.stdout.write(`${frame}${" ".repeat(2048)}\n`);
          break;
        default:
          process.stdout.write(`${frame}\n`);
      }
    });
  }
  process.on("SIGTERM", () => {
    if (hang === "stop") return stalled();
    writeFileSync(join(/** @type {string} */ (state), "connections.json"), JSON.stringify(connections));
    dump(true);
    process.exit(0);
  });
  // The port asked for first: the control's own, which the system picks, could otherwise be it.
  server.listen(Number(port), "127.0.0.1", () => {
    control.listen(0, "127.0.0.1", () => {
      writeFileSync(join(/** @type {string} */ (state), `control-${process.pid}`), String(/** @type {net.AddressInfo} */ (control.address()).port));
      const mode = process.env.STAND_IN_READY_MODE ?? (process.env.PROBE_OWN_HTTP1 === "1" ? "on" : "off");
      const strict = options.includes("--strict-pipelining") && !process.env.STAND_IN_IGNORE_STRICT ? " strict_pipelining=on" : "";
      if (hang === "startup") stalled();
      else process.stderr.write(`READY ${configuration} on ${port}${mode === "legacy" ? "" : ` own_http1=${mode}`}${strict}\n`);
    });
  });
}
