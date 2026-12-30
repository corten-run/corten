// node --test bench/request-cost/probe.test.mjs
// The client against a stand-in server; it needs no probe.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { once } from "node:events";
import net from "node:net";
import { zstdCompressSync } from "node:zlib";
import test from "node:test";
import { mkdtempSync, appendFileSync, existsSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { Connection, WithoutConfiguration, checkFileRepresentation, connect, feedReleases, send, sendEach, start } from "./probe.mjs";
import { checkDiscardReads, discardTask, expectContinue } from "./abandoned-upload.mjs";
import { checkClosingDrains } from "./closing-drain.mjs";
import { checkBodyResets, checkBodyResetTrace } from "./body-reset.mjs";
import { checkResetOwnTrace, RESET_OWN_SEQUENCE } from "./reset-own.mjs";
import { resetDumpStart, warmDumpStart, warmDumpEnd } from "./socket-events.mjs";
import { WARM } from "./figures.mjs";
import { checkFinReplies, quietCalls, witnessedQuiet } from "./fin-reply.mjs";
import { checkOfferWrites, offerCalls } from "./stalled-offer.mjs";
import { abandonedUpload, cases, CONTINUE, postReadBounds, resetUpload, SERVER_ALONE_REFUSAL } from "./requests.mjs";
import { blockedPoll, checkFeedClose, checkPostReads, checkRefusalClose, checkSplitReads, followFeeds, followReads, POST_CLOSE_SEQUENCE, REFUSAL_CLOSE_SEQUENCE } from "./split-reads.mjs";
import { answer } from "./test-answer.mjs";
import { reportCase, syscallWindow } from "./syscalls.mjs";

test("a missing server-alone configuration is an unavailable case", { skip: process.platform !== "linux" }, async (t) => {
  const directory = mkdtempSync(join(tmpdir(), "request-cost-server-alone-"));
  t.after(() => rmSync(directory, { recursive: true, force: true }));
  const binary = join(directory, "probe");
  writeFileSync(binary, `#!/bin/sh\nprintf '%s\\n' '${SERVER_ALONE_REFUSAL}' >&2\nexit 1\n`, { mode: 0o755 });
  await assert.rejects(start(binary, "server-alone", { cpu: "0", port: 8123, deadline: AbortSignal.timeout(5000) }), (error) => {
    assert.ok(error instanceof WithoutConfiguration);
    assert.equal(error.message, SERVER_ALONE_REFUSAL);
    return true;
  });
});

test("native syscall totals subtract warm calls and count completed calls on all threads", async () => {
  const trace = [
    "17 clone3(0x1234, 0x58) = 0x12",
    "17 accept4(0x3, 0, 0, 0) = 0xa",
    "17 epoll_ctl(0x4, 0x1, 0xa, 0x1234) = 0",
    "18 clock_nanosleep(0x1, 0, 0, 0 <unfinished ...>",
    "17 sendto(0xa, 0x1000, 0x40, 0, 0, 0) = 0x40",
    "17 recvfrom(0xa, 0x1234, 0xa00, 0, 0, 0) = -1 EAGAIN (Resource temporarily unavailable)",
    "18 <... clock_nanosleep resumed>) = 0",
    "17 writev(0xa, 0x2000, 0x2) = 0x10",
    "17 sendto(0xa, 0x2000, 0x30, 0, 0, 0) = 0x30",
    "17 close(0xa) = 0",
    "18 +++ exited with 0 +++",
    "17 +++ exited with 0 +++", "",
  ].join("\n");
  const read = (text) => syscallWindow(text, 17, 64, 128);
  assert.deepEqual(Object.fromEntries(read(trace)), { epoll_ctl: 0, sendto: 1, recvfrom: 1, clock_nanosleep: 1, writev: 1 });
  const report = await reportCase("head", "get", async () => read(trace));
  assert.match(report, /epoll_ctl \| 0 \| 0 \|/);
  assert.match(report, /Total\*\* \| 4 \| 0\.004 \|/);
  for (const bad of ["", trace.trimEnd(), trace.replace("17 recvfrom", "bad 17 recvfrom"),
    trace.replace("clock_nanosleep resumed", "futex resumed"), trace.replace("= 0x30\n", "= 0x31\n"),
    trace.replace("17 close(0xa)", "17 close(0xb)"), trace.replace("17 +++ exited with 0 +++\n", ""),
    trace.replace("18 +++ exited with 0 +++\n", "")]) {
    assert.match(await reportCase("head", "get", async () => read(bad)), /unavailable \| unavailable \|$/);
  }
  assert.match(await reportCase("head", "get", async () => { throw new Error("strace not installed"); }), /unavailable/);
});

const forkTrace = [
  "17 fork() = 0x12",
  "17 accept4(0x3, 0, 0, 0) = 0xa",
  "17 sendto(0xa, 0x1000, 0x40, 0, 0, 0) = 0x40",
  "18 openat(0xffffff9c, 0x1234, 0) = 0xa",
  "18 write(0xa, 0x1000, 0x40) = 0x40",
  "18 close(0xa) = 0",
  "18 +++ exited with 0 +++",
  "17 recvfrom(0xa, 0x1234, 0xa00, 0, 0, 0) = 0x20",
  "17 sendto(0xa, 0x2000, 0x40, 0, 0, 0) = 0x40",
  "17 close(0xa) = 0",
  "17 +++ exited with 0 +++", "",
];

test("a fork's private fd counts calls but cannot supply either socket cut or close", () => {
  const read = (rows) => syscallWindow(rows.join("\n"), 17, 64, 128);
  assert.deepEqual(Object.fromEntries(read(forkTrace)), { sendto: 1, openat: 1, write: 1, close: 1, recvfrom: 1 });
  assert.throws(() => read(forkTrace.filter(line => !line.startsWith("17 close"))));
  assert.throws(() => read(["17 clone3(0x1000, 0x58) = 0x12", ...forkTrace.slice(1)]));
});

test("every known child needs an exit, even when its entire trace is missing", async () => {
  const parent = forkTrace.filter(line => !line.startsWith("18 ")).join("\n");
  for (const call of ["fork()", "vfork()", "clone(0x400, 0)", "clone3(0x1234, 0x58)"]) {
    const read = async () => syscallWindow(parent.replace("fork()", call), 17, 64, 128);
    assert.match(await reportCase("head", "get", read), /unavailable \| unavailable \|$/);
  }
  const early = parent.replace("17 fork() = 0x12", [
    "17 clone(0x400, 0 <unfinished ...>", "18 exit(0) = ?", "18 +++ exited with 0 +++",
    "17 <... clone resumed>) = 0x12",
  ].join("\n"));
  assert.equal(syscallWindow(early, 17, 64, 128).get("recvfrom"), 1);
});

test("a thread observed between cuts needs a successful creation, even if it runs before clone3 resumes", async () => {
  const creation = "17 clone3(0x1234, 0x58) = 0x12";
  const child = "18 gettid() = 0x12";
  const trace = [
    "17 accept4(0x3, 0, 0, 0) = 0xa",
    "17 sendto(0xa, 0x1000, 0x40, 0, 0, 0) = 0x40",
    creation, child,
    "17 sendto(0xa, 0x2000, 0x40, 0, 0, 0) = 0x40",
    "18 +++ exited with 0 +++",
    "17 close(0xa) = 0",
    "17 +++ exited with 0 +++", "",
  ].join("\n");
  const read = (text) => syscallWindow(text, 17, 64, 128);
  const early = trace.replace(creation + "\n" + child, [
    "17 clone3(0x1234, 0x58 <unfinished ...>", child, "17 <... clone3 resumed>) = 0x12",
  ].join("\n"));
  for (const complete of [trace, early]) {
    assert.deepEqual(Object.fromEntries(read(complete)), { sendto: 1, clone3: 1, gettid: 1 });
  }
  const missing = trace.replace(creation + "\n", "");
  assert.match(await reportCase("head", "get", async () => read(missing)), /unavailable \| unavailable \|$/);
});

test("a child ID declared twice or equal to the root cannot stand for two lifetimes", async () => {
  const trace = [
    "17 accept4(0x3, 0, 0, 0) = 0xa",
    "17 sendto(0xa, 0x1000, 0x40, 0, 0, 0) = 0x40",
    "17 clone3(0x1234, 0x58) = 0x12",
    "18 gettid() = 0x12",
    "18 +++ exited with 0 +++",
    "17 sendto(0xa, 0x2000, 0x40, 0, 0, 0) = 0x40",
    "17 close(0xa) = 0",
    "17 +++ exited with 0 +++", "",
  ].join("\n");
  const read = (text) => syscallWindow(text, 17, 64, 128);
  assert.deepEqual(Object.fromEntries(read(trace)), { sendto: 1, clone3: 1, gettid: 1 });
  // A reused ID whose second lifetime left no records, and a creation that
  // returns the root's own ID, must both refuse rather than undercount.
  const reused = trace.replace("18 +++ exited with 0 +++\n", "18 +++ exited with 0 +++\n17 clone3(0x1234, 0x58) = 0x12\n");
  const root = trace.replace("17 clone3(0x1234, 0x58) = 0x12\n", "17 clone3(0x1234, 0x58) = 0x12\n17 fork() = 0x11\n");
  for (const bad of [reused, root]) {
    assert.match(await reportCase("head", "get", async () => read(bad)), /unavailable \| unavailable \|$/);
  }
});

const skipPython = process.platform !== "linux" || spawnSync("python3", ["--version"]).status !== 0;
test("aborting a stopped tracer reaps it and its probe before the next case", {
  skip: skipPython ||
    spawnSync("strace", ["-f", "-q", "--kill-on-exit", "-o", "/dev/null", "true"]).status !== 0,
}, async (t) => {
  const dir = mkdtempSync(join(tmpdir(), "stalled-tracer-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const binary = join(dir, "probe");
  const cpu = /^Cpus_allowed_list:\s*(\d+)/m.exec(readFileSync("/proc/self/status", "utf8"))[1];
  const options = { cpu, port: 8080, syscallLog: join(dir, "trace") };
  writeFileSync(binary, `#!/usr/bin/env python3
import os, signal, sys
signal.signal(signal.SIGTERM, lambda *_: sys.exit(0))
if os.path.exists(__file__ + ".ids"):
    print("READY api on 8080", file=sys.stderr)
else:
    tracer = next(line.split()[1] for line in open("/proc/self/status") if line.startswith("TracerPid:"))
    with open(__file__ + ".tmp", "w") as out:
        print(os.getpid(), tracer, file=out)
    os.rename(__file__ + ".tmp", __file__ + ".ids")
signal.pause()
`, { mode: 0o755 });
  const cancel = new AbortController();
  const deadline = AbortSignal.any([cancel.signal, AbortSignal.timeout(10_000)]);
  const row = reportCase("head", "get", async () => {
    const probe = await start(binary, "api", { ...options, deadline });
    await probe.stop();
    return new Map();
  });
  while (!existsSync(binary + ".ids")) await sleep(10, undefined, { signal: deadline });
  const [pid, tracer] = readFileSync(binary + ".ids", "utf8").trim().split(" ").map(Number);
  assert.ok(tracer > 1);
  process.kill(tracer, "SIGSTOP");
  try {
    while (!/^State:\s+T/m.test(readFileSync("/proc/" + tracer + "/status", "utf8"))) await sleep(10, undefined, { signal: deadline });
    cancel.abort();
    assert.match(await Promise.race([row, sleep(2000, "still pending", { ref: false })]), /unavailable \| unavailable \|$/);
    for (const id of [pid, tracer]) assert.equal(existsSync("/proc/" + id), false);
  } finally {
    cancel.abort();
    // Release a stalled old collector even when the regression fails.
    if (existsSync("/proc/" + pid + "/status") &&
        Number(/^TracerPid:\s*(\d+)/m.exec(readFileSync("/proc/" + pid + "/status", "utf8"))?.[1]) === tracer) {
      process.kill(tracer, "SIGCONT");
    }
    await row;
  }
  const next = await start(binary, "api", { ...options, deadline: AbortSignal.timeout(5000) });
  await next.stop();
});

/** @param {import("node:test").TestContext} t @param {string} script */
async function fakeTracer(t, script) {
  const dir = mkdtempSync(join(tmpdir(), "failed-tracer-"));
  const path = process.env.PATH;
  t.after(() => {
    process.env.PATH = path;
    rmSync(dir, { recursive: true, force: true });
  });
  process.env.PATH = dir + ":" + path;
  writeFileSync(join(dir, "strace"), `#!/usr/bin/env python3\n${script}`, { mode: 0o755 });
  const cpu = /^Cpus_allowed_list:\s*(\d+)/m.exec(readFileSync("/proc/self/status", "utf8"))[1];
  const probe = await start("unused", "api", { cpu, port: 8080, syscallLog: join(dir, "trace"), deadline: AbortSignal.timeout(5000) });
  return { dir, probe };
}

test("a successful probe cannot hide a failed tracer", { skip: skipPython }, async (t) => {
  // Like strace -I 3, the parent ignores the group's normal stop signal.
  const { probe } = await fakeTracer(t, `
import os, signal, sys
signal.signal(signal.SIGTERM, signal.SIG_IGN)
if os.fork() != 0:
    assert os.wait()[1] == 0
    sys.exit(7)
signal.signal(signal.SIGTERM, lambda *_: sys.exit(0))
print("READY api on 8080", file=sys.stderr)
signal.pause()
`);
  await assert.rejects(probe.stop(), /probe and tracer/);
});

test("a tracer that exits without its probe cannot hold the supervisor open", { skip: skipPython }, async (t) => {
  const { dir, probe } = await fakeTracer(t, `
import os, signal, sys
signal.pthread_sigmask(signal.SIG_BLOCK, {signal.SIGTERM})
if os.fork() == 0:
    signal.alarm(15)
    with open(__file__ + ".pid", "w") as out:
        print(os.getpid(), file=out)
    print("READY api on 8080", file=sys.stderr)
    signal.pause()
else:
    signal.sigwait({signal.SIGTERM})
`);
  const pid = readFileSync(join(dir, "strace.pid"), "utf8").trim();
  await assert.rejects(probe.stop(), /probe and tracer/);
  assert.ok(!existsSync(`/proc/${pid}`));
});

test("the abandoned-upload fixture never finishes its HTTP body and straddles the discard cap by one byte", () => {
  const atCap = abandonedUpload(8123, true);
  const below = abandonedUpload(8123, false);
  assert.deepEqual(atCap.head, below.head);
  assert.equal(atCap.head.latin1Slice(), "POST /discard HTTP/1.1\r\nHost: localhost:8123\r\nContent-Length: 32768\r\nExpect: 100-continue\r\n\r\n");
  assert.deepEqual(atCap.first, Buffer.from("x"));
  assert.deepEqual(below.first, atCap.first);
  assert.equal(atCap.tail.length, 24 * 1024);
  assert.deepEqual(below.tail, atCap.tail.subarray(1));
  assert.ok(atCap.first.length + atCap.tail.length < 32768);
});

test("the upload waits for one exact interim answer rather than accepting a final or incomplete one", async () => {
  async function* pieces(...chunks) { for (const chunk of chunks) yield Buffer.from(chunk); }
  const wire = "HTTP/1.1 100 Continue\r\n\r\n";
  const stream = pieces(wire.slice(0, 10), wire.slice(10), "final");
  assert.deepEqual(await expectContinue(stream), Buffer.from(wire));
  assert.deepEqual(await stream.next(), { value: Buffer.from("final"), done: false });
  for (const wrong of ["HTTP/1.1 417 Expectation Failed\r\n\r\n", wire.slice(0, -1), wire + wire, wire + "premature final"]) {
    await assert.rejects(expectContinue(pieces(wrong)), /not one exact 100 Continue/);
  }
});

const accept = "SYSCALL[7,1](288) sys_accept4 ( 3, 0x10, 0x20, 526336 ) [sync] --> Success(0x4)";
const close = "SYSCALL[7,1](3) sys_close ( 4 ) [sync] --> Success(0x0)";
const read = (result, fd = 4, size = 4096, flags = 0) => `SYSCALL[7,1](45) sys_recvfrom ( ${fd}, 0x123, ${size}, ${flags}, 0x0, 0x0 ) ${result}`;
const data = read("[sync] --> Success(0x25)");
const eof = read("[sync] --> Success(0x0)");
const write = (result = "[sync] --> Success(0x2)", fd = 4) => `SYSCALL[7,1](20) sys_writev ( ${fd}, 0x123, 1 ) ${result}`;
const plan = { requestBytes: 37, connections: 1 };

test("quiet-bound counts require the production arm and the expected last-reply branch", () => {
  const part = (/** @type {string} */ name, /** @type {number} */ n) => `cfn=${name}\ncalls=${n} 0x0\n0x0 100\n`;
  const unrelated = part("tokio::time::sleep", 240) + part("corten::h1::timer_elsewhere", 240) +
    part("corten::h1::Conn<I>::write_last_again", 240) + part("probe::Conn<I>::write_last", 240);
  const arm = part("corten::h1::timer", 239) + part("corten::h1::timer'2", 1);
  const fire = part("<corten::h1::Conn<corten::watch::Watched<TcpStream>>>::write_last", 240);
  assert.deepEqual(quietCalls(unrelated + arm + fire), { armed: 240, fired: 240 });
  assert.deepEqual(quietCalls(unrelated + arm + fire.replace("cfn=", "fn=")), { armed: 240, fired: 0 });
  assert.ok(witnessedQuiet(quietCalls(arm + fire), 240, true));
  assert.ok(witnessedQuiet(quietCalls(arm), 240, false));
  for (const [profile, timedOut] of [[unrelated, true], [fire, true], [arm, true], [arm + fire, false]]) {
    assert.equal(witnessedQuiet(quietCalls(String(profile)), 240, Boolean(timedOut)), false);
  }
});

test("a stalled offer's writes and shutdown follow that socket's EOF", async () => {
  const plan = { requestBytes: 37, connections: 1 };
  const shut = "SYSCALL[7,1](48) sys_shutdown ( 4, 1 ) [sync] --> Success(0x0)";
  const complete = [accept, data, eof, write(), shut, close];
  assert.deepEqual(await checkOfferWrites(complete, plan), plan);
  assert.deepEqual(await checkOfferWrites([...complete, ...complete], { ...plan, connections: 2 }), { ...plan, connections: 2 });
  for (const [lines, why] of [
    [[accept, data, write(), eof, shut, close], /did not write the small batch once after EOF/],
    [[accept, eof, write(), shut, close], /saw EOF before the whole batch/],
    [[accept, data, read("[sync] --> Failure(0x68)"), write(), shut, close], /kernel read error rather than EOF/],
    [[accept, data, read("[sync] --> Success(0)", 9), write(), shut, close], /did not write the small batch once after EOF/],
    [[accept, data, eof, write(), write(), shut, close], /did not write the small batch once after EOF/],
    [[accept, data, eof, write(), shut, shut, close], /did not shut its write side once/],
    [[accept, data, eof, write(), close], /closed without the completed write-side shutdown/],
    [[accept, data, eof, write(), shut], /lacks a completed close/],
  ]) {
    assert.ok(why instanceof RegExp && Array.isArray(lines));
    await assert.rejects(checkOfferWrites(lines, plan), why);
  }
});

test("a count uses calls to the production offer, not the adapter or a name prefix", () => {
  const part = (name, n) => `cfn=${name}\ncalls=${n} 0x0\n0x0 100\n`;
  const other = part("probe::stalled_offer::offer", 400) + part("corten::h1::Conn::offer_again", 5);
  const hit = part("<corten::h1::Conn<corten::watch::Watched<probe::StalledOffer<TcpStream>>>>::offer", 239);
  assert.equal(offerCalls(other + hit + part("corten::h1::Conn<I>::offer", 1)), 240);
  assert.equal(offerCalls(other + hit.replace("cfn=", "fn=")), 0);
});

test("an incomplete body reset is proved by a same-socket read error after the interim and prefix", async (t) => {
  const plan = { head: 37, first: 1, connections: 1 };
  const ok = (nr, name, args, result = "Success(0x0)") =>
    `SYSCALL[7,1](${nr}) sys_${name} ( ${args} ) [sync] --> ${result}`;
  const clock = ok(228, "clock_gettime", "1, 0x123");
  const clocks = (n) => Array(n).fill(clock);
  const continued = ok(44, "sendto", "4, 0x123, 25, 16384, 0x0, 0", `Success(${CONTINUE.length})`);
  const notify = ok(1, "write", "8, 0x123, 8", "Success(8)");
  const first = read("[sync] --> Success(1)");
  const reset = read("[sync] --> Failure(0x68)");
  const asyncReset = [read("--> [async] ..."), "SYSCALL[7,2](45) ... [async] --> Failure(0xb)", "SYSCALL[7,1](45) ... [async] --> Failure(0x68)"];
  const poll = "SYSCALL[7,1](232) sys_epoll_wait ( 6, 0x111, 1024, -1 ) --> [async] ...";
  const wake = "SYSCALL[7,1](232) ... [async] --> Success(0x1)";
  const interrupted = wake.replace("Success(0x1)", "Failure(0x4)");
  const repair = [interrupted, ...clocks(3), poll];
  const turn = [poll, wake];
  const next = [wake, ...clocks(2)];
  const listenerEmpty = accept.replace("Success(0x4)", "Failure(0xb)");
  const setup = [accept, ok(233, "epoll_ctl", "5, EPOLL_CTL_DEL, 4, 0x123"), ok(54, "setsockopt", "4, 6, 1, 0x123, 4"), listenerEmpty];
  const waiting = [...setup, read("[sync] --> Failure(0xb)"), clock, ...turn, ...clocks(3), ...turn, ...clocks(2)];
  const interim = [...waiting, data, clock, notify, continued];
  const prefix = [...interim, ...clocks(2), ...turn, ...clocks(4), ...turn, ...clocks(2), first, ...clocks(2), ...turn, ...clocks(2)];
  const noWakeInterim = [...waiting, data, clock, continued];
  const finish = [ok(48, "shutdown", "4, 1", "Failure(0x6b)"), ok(233, "epoll_ctl", "5, EPOLL_CTL_MOD, 4, 0x0"), close, clock, poll];
  const complete = [...prefix, ...asyncReset, ...finish];
  const noWakeComplete = [...noWakeInterim, ...clocks(2), poll, wake, ...clocks(2), first, ...clocks(2), ...turn, ...clocks(2), ...asyncReset, ...finish];
  const countedTrace = (lines, bounds = plan) => checkBodyResets([...lines, resetDumpStart], bounds);
  const receipt = (bounds) => ({ ...bounds, sequence: "parked-upload-reset/v6" });
  const two = { ...plan, connections: 2 };
  const counted = { ...plan, connections: WARM + 1 };
  const warm = Array.from({ length: WARM }, (_, i) => i ? [...next, ...complete] : complete).flat();
  await t.test("accepts the hosted setsockopt descriptor with unrelated upper register bits", async () => {
    const hosted = ok(54, "setsockopt", "133143986186, 6, 1, 0x1ffefeddb0, 4");
    const lines = complete.map(line => line.startsWith("SYSCALL[7,1](54)") ? hosted : line
      .replace("Success(0x4)", "Success(0xa)").replace("( 4", "( 10")
      .replace("EPOLL_CTL_DEL, 4,", "EPOLL_CTL_DEL, 10,").replace("EPOLL_CTL_MOD, 4,", "EPOLL_CTL_MOD, 10,"));
    assert.deepEqual(await countedTrace(lines), receipt(plan));
    await assert.rejects(countedTrace(lines.with(2, hosted.replace("133143986186", "133143986187"))),
      /expected setsockopt\("10".*133143986187/);
  });
  await t.test("normalizes only 32-bit arguments and still refuses descriptor aliases", async () => {
    const rows = complete.map(line => line
      .replace("( 3, 0x10, 0x20, 526336", "( 0xffffffff00000003, 0x10, 0x20, 0x100080800")
      .replace("( 5, EPOLL_CTL_", "( 0x100000005, EPOLL_CTL_")
      .replace(/EPOLL_CTL_(?:DEL|MOD), 4,/, args => args.replace(" 4,", " 0x100000004,"))
      .replace("( 4, 6, 1, 0x123, 4", "( 0x100000004, 0x100000006, 0x100000001, 0x123, 0x100000004")
      .replace("( 4, 0x123, 4096, 0,", "( 0x100000004, 0x123, 4096, 0x100000000,")
      .replace("( 1, 0x123", "( 0x100000001, 0x123")
      .replace("( 6, 0x111, 1024, -1", "( 0x100000006, 0x111, 4294968320, 18446744073709551615")
      .replace("( 8, 0x123, 8", "( 0x100000008, 0x123, 8")
      .replace("( 4, 0x123, 25, 16384, 0x0, 0", "( 0x100000004, 0x123, 25, 0x100004000, 0x0, 0x100000000")
      .replace("( 4, 1 )", "( 0x100000004, 0x100000001 )").replace("( 4 )", "( 0x100000004 )"));
    assert.deepEqual(await countedTrace(rows), receipt(plan));
    for (const [from, to, why] of [
      ["0x100000008, 0x123, 8", "0x100000004, 0x123, 8", /expected distinct descriptors/],
      ["0x100004000, 0x0,", "0x100004000, 0x100000000,", /expected sendto/],
      ["0x123, 25, 0x100004000", "0x123, 4294967321, 0x100004000", /expected sendto/],
      ["0xffffffff00000003", "18446744073709551619", /expected accept4/],
    ]) await assert.rejects(countedTrace(rows.map(line => line.replace(from, to))), why);
  });
  await t.test("a syscall argument refusal shows the expected fields and the observed arguments", async () => {
    const withOption = (args) => countedTrace([...setup.slice(0, 2), ok(54, "setsockopt", args)]);
    const expected = String.raw`body reset trace expected setsockopt("4", "6", "1", /^0x[\da-f]*[1-9a-f][\da-f]*$/, "4"), got setsockopt`;
    for (const args of [["4", "6", "2", "0xabc", "4"], ["4", "6", "1", "0xabc", "4", "0"]]) {
      await assert.rejects(withOption(args.join(", ")), { message: expected + "(" + args.map(x => JSON.stringify(x)).join(", ") + ")" });
    }
    const oversized = ["9".repeat(2048), ...Array(99).fill("0")];
    await assert.rejects(withOption(oversized.join(", ")), error =>
      error instanceof Error && error.message.startsWith(expected) && error.message.includes("...") &&
      error.message.includes("92 more") && error.message.length <= 300);
  });
  await t.test("refuses every other serving-thread call between connections", async () => {
    for (const [nr, name] of [[7, "poll"], [270, "pselect6"], [426, "io_uring_enter"], [777, "unknown_call"]]) {
      await assert.rejects(countedTrace([...complete, ...next, ok(nr, name, "0"), ...complete], two), /body reset trace/);
    }
  });
  await t.test("refuses the observed private futex wait and the clock thread's page purge", async () => {
    // One real Valgrind 3.26 accept through the following EAGAIN, PID and addresses rebased.
    const rows = readFileSync(new URL("./fixtures/body-reset-contended.trace", import.meta.url), "utf8").trimEnd().split(/\r?\n/);
    await assert.rejects(countedTrace(rows),
      /unsupported syscall at warmup entry 4: sys_futex \(202\).*expected accept4 then result -11/);
    // Even if the serving thread didn't have to wait, the window counted this other work.
    for (const name of ["madvise", "futex"]) {
      const row = rows.find(line => line.startsWith("SYSCALL[7,2]") && line.includes("sys_" + name)) ?? assert.fail(name);
      await assert.rejects(countedTrace(complete.toSpliced(setup.length - 1, 0, row)), { message: `body reset trace has an off-thread ${name} during warmup` });
      // The same entry with a number that disagrees with its name is still that call.
      const renumbered = row.replace(/^(SYSCALL\[\d+,\d+\]\()\d+(\))/, "$1777$2");
      assert.notEqual(renumbered, row);
      await assert.rejects(countedTrace(complete.toSpliced(setup.length - 1, 0, renumbered)), { message: `body reset trace has an off-thread ${name} during warmup` });
    }
  });
  await t.test("identifies the unknown syscall or wrong number without publishing arguments", async () => {
    const pointer = "0x1ffefeddb0";
    const args = `3, ${pointer}, 0x0, 526336`;
    for (const [nr, name] of [[777, "unknown_call"], [43, "accept4"]]) {
      const rejected = ok(nr, name, args, "Failure(0xb)");
      const lines = complete.with(setup.length - 1, rejected);
      await assert.rejects(countedTrace(lines), {
        message: `body reset trace has an unsupported syscall at warmup entry 4: sys_${name} (${nr}), args [dec:1, hex:10, hex:1, dec:6]; expected accept4 then result -11`,
      });
    }
  });
  await t.test("names both valid paths when a syscall replaces the optional clock or first read", async () => {
    const lines = complete.with(setup.length, ok(777, "unknown_call", ""));
    await assert.rejects(countedTrace(lines), {
      message: "body reset trace has an unsupported syscall at warmup entry 5: sys_unknown_call (777), args []; expected clock_gettime then result 0, or recvfrom then result -11",
    });
  });
  await t.test("bounds the refusal for oversized names, numbers and arguments", async () => {
    const secret = "private_argument";
    const rejected = ok("9".repeat(1000), "unknown_" + "x".repeat(1000),
      ["0x" + "b".repeat(1000), secret, ...Array(20).fill("-99")].join(", "));
    await assert.rejects(countedTrace(complete.with(setup.length - 1, rejected)), error =>
      error instanceof Error &&
      error.message.includes("warmup entry 4: sys_unknown_") &&
      error.message.includes("args [hex:99+, symbol, signed:2") &&
      error.message.includes("16 more]; expected accept4 then result -11") &&
      !error.message.includes(secret) && !error.message.includes("bbbb") && !error.message.includes("9999") &&
      !error.message.includes("-99") && error.message.length <= 300 && !error.message.includes("\n"));
  });
  await t.test("refuses duplicate and orphan wait completions", async () => {
    for (const orphan of [wake, interrupted]) {
      await assert.rejects(countedTrace([...complete, wake, orphan, ...clocks(2), ...complete], two), /unmatched syscall result/);
    }
  });
  await t.test("cannot end the counted dump on an interrupted poll", async () => {
    await assert.rejects(checkBodyResets([...complete, resetDumpStart, interrupted], plan), /body reset trace/);
  });
  await t.test("the warmup connection count does not authorize a dump interrupt", async () => {
    for (const cuts of [[...repair], [...repair, warmDumpStart, warmDumpEnd], [warmDumpStart, warmDumpEnd, ...repair]]) {
      await assert.rejects(countedTrace([...warm, ...cuts, ...next, ...complete], counted), /body reset trace/);
    }
  });
  await t.test("refuses extra reactor turns before the counted dump", async () => {
    const extraTurns = Array.from({ length: 100 }, () => turn).flat();
    await assert.rejects(countedTrace([...complete, wake.replace("0x1", "0x2"), ...extraTurns]), /blocked final poll/);
  });
  await t.test("refuses an unverified serving-thread epoll_pwait2", async () => {
    const pwait2 = poll.replace("(232) sys_epoll_wait", "(441) sys_epoll_pwait2").replace(", -1 )", ", 0x0, 0x0, 8 )");
    const result = wake.replace("(232)", "(441)").replace("0x1", "0x2");
    await assert.rejects(countedTrace([...waiting, pwait2, result, ...complete.slice(waiting.length)]), /unsupported syscall/);
  });
  await t.test("requires one same-listener EAGAIN after every successful accept", async () => {
    const failedAccept = accept.replace("Success(0x4)", "Failure(0x4)");
    for (const unexpected of [failedAccept, listenerEmpty]) {
      await assert.rejects(countedTrace([...complete, ...next, unexpected, ...complete], two), /new accepted socket/);
    }
    for (const replacement of [[], [failedAccept], [listenerEmpty, listenerEmpty], [listenerEmpty.replace("( 3,", "( 7,")]]) {
      await assert.rejects(countedTrace(complete.toSpliced(setup.length - 1, 1, ...replacement)), /body reset trace/);
    }
  });
  assert.deepEqual(await countedTrace(complete), receipt(plan));
  assert.deepEqual(await countedTrace(noWakeComplete), receipt(plan));
  await assert.rejects(countedTrace([...complete, ...next, ...noWakeComplete], two), /same wake sequence/);
  await assert.rejects(countedTrace([...interim, ...clocks(2), ...turn, ...clocks(2), first, ...clocks(2), ...turn, ...clocks(2), ...asyncReset, ...finish]), /body reset trace/);
  await assert.rejects(countedTrace([...interim, ...clocks(2), ...turn, ...clocks(4), ...turn, ...turn, ...clocks(2), first, ...clocks(2), ...turn, ...clocks(2), ...asyncReset, ...finish]), /body reset trace/);
  await assert.rejects(countedTrace([], { ...plan, connections: 0 }), /body reset trace/);
  assert.deepEqual(await countedTrace(complete.toSpliced(setup.length, 0, clock.replace("( 1,", "( 6,"))), receipt(plan));
  assert.deepEqual(await countedTrace([...complete, ...next, ...complete], two), receipt(two));
  await assert.rejects(checkBodyResets(complete, plan), /body reset trace/);
  await assert.rejects(countedTrace([...complete, ...repair]), /blocked final poll/);
  await assert.rejects(checkBodyResets([...complete, resetDumpStart, wake], plan), /blocked final poll/);
  await assert.rejects(checkBodyResets([...complete, resetDumpStart, ...repair, ...repair], plan), /blocked final poll/);
  await t.test("replays both dump extents without consuming shutdown", async (t) => {
    const directory = mkdtempSync(join(tmpdir(), "body-reset-trace-"));
    const path = join(directory, "syscalls");
    t.after(() => rmSync(directory, { recursive: true }));
    writeFileSync(path, warm.join("\n") + "\n");
    const append = (lines) => { appendFileSync(path, [...lines, ""].join("\n")); return statSync(path).size; };
    const cuts = { warmBefore: statSync(path).size, warmAfter: append(repair), before: append([...next, ...complete]), after: append(repair) };
    const shutdown = append([wake, ...turn]);
    assert.deepEqual(await checkBodyResetTrace(path, cuts, counted), receipt(counted));
    for (const key of Object.keys(cuts)) {
      await assert.rejects(checkBodyResetTrace(path, { ...cuts, [key]: cuts[key] - 1 }, counted), /partial line/);
    }
    await assert.rejects(checkBodyResetTrace(path, { ...cuts, after: shutdown }, counted), /blocked final poll/);
    const withMismatch = complete.with(setup.length - 1, listenerEmpty.replace("(288)", "(43)"));
    await assert.rejects(countedTrace([...warm, warmDumpStart, ...repair, warmDumpEnd, ...next, ...withMismatch], counted), {
      message: "body reset trace has an unsupported syscall at counted entry 6: sys_accept4 (43), args [dec:1, hex:2, hex:2, dec:6]; expected accept4 then result -11",
    });
  });
  for (const [name, between] of [
    ["two ready events", [wake.replace("0x1", "0x2"), ...clocks(2)]],
    ["a zero-event wake and an extra poll", [wake.replace("0x1", "0x0"), ...turn]],
    ["an accept before the wake", []],
    ["an extra poll after a one-event wake", [...next, ...turn]],
    ["an interrupted poll outside the warmup dump", [...repair, ...next]],
  ]) await t.test(`refuses ${name} between connections`, async () => {
    await assert.rejects(countedTrace([...complete, ...between, ...complete], two), /body reset trace/);
  });
  for (const lines of [
    [accept, data, continued, first, reset, close], // old, unwitnessed sequence
    complete.toSpliced(interim.length, 4), // shared ready turn before the first byte
    complete.with(waiting.indexOf(wake), wake.replace("0x1", "0x2")),
    complete.with(waiting.indexOf(poll), poll.replace(", -1", ", 0")),
    ...[eof, read("[sync] --> Failure(0x6e)"), read("[sync] --> Failure(0x68)", 5),
      read("[sync] --> Failure(0x68)", 4, 4096, 2)].map((line) => [...prefix, line, ...finish]),
    [...interim, reset, close], [...prefix, write("[sync] --> Failure(0xb)"), reset, ...finish],
    [...prefix, reset, write(), ...finish], [...prefix, reset, write("[sync] --> Failure(0x20)"), ...finish],
    [...prefix, reset], [...prefix, reset, close], [...prefix, accept, reset, close], [...complete, wake, accept],
    complete.with(interim.indexOf(notify), notify.replace("( 8,", "( 4,")),
    complete.with(complete.indexOf(close), close.replace("Success", "Failure")),
    [...setup, clock, ...complete.slice(setup.length)], // only the coarse clock is optional here
    complete.toSpliced(waiting.indexOf(clock), 0, clock),
    complete.toSpliced(prefix.length + 1, 0, clock), // an entry before the preceding call returned
    complete.with(prefix.length + 2, asyncReset[2].replace("(45)", "(3)")),
  ]) await assert.rejects(countedTrace(lines), /body reset trace/);

  await t.test("the warmup dump may interrupt one poll but still needs a new poll and one-event result", async () => {
    for (const during of [[], repair]) {
      assert.deepEqual(await countedTrace([...warm, warmDumpStart, ...during, warmDumpEnd, ...next, ...complete], counted), receipt(counted));
    }
    for (const between of [
      [warmDumpStart, interrupted, warmDumpEnd],
      [warmDumpStart, ...repair, warmDumpEnd], // no one-event result before the next accept
      [warmDumpStart, ...repair, ...repair, warmDumpEnd, ...next],
      [warmDumpStart, ...repair, warmDumpEnd, wake.replace("0x1", "0x0"), ...turn],
    ]) await assert.rejects(countedTrace([...warm, ...between, ...complete], counted), /body reset trace/);
  });
});

test("a closing drain proves the direct kernel read after writing and shutting the same socket", async () => {
  const plan = { head: 37, tail: 4099, connections: 1 };
  const shutdown = "SYSCALL[7,1](48) sys_shutdown ( 4, 1 ) [sync] --> Success(0x0)";
  const first = read("[sync] --> Success(39)");
  const one = read("[sync] --> Success(1)", 4, 1);
  const rest = read("[sync] --> Success(4096)");
  const complete = [accept, first, write(), shutdown, one, rest, eof, close];
  assert.deepEqual(await checkClosingDrains(complete, plan), plan);
  assert.deepEqual(await checkClosingDrains([accept, first, write(), shutdown, read("[sync] --> Failure(0xb)", 4, 1), one, rest, eof, close], plan), plan);
  const two = { ...plan, connections: 2 };
  assert.deepEqual(await checkClosingDrains([...complete, ...complete], two), two);
  const other = complete.map((line, at) => at === 0 ? line.replace("Success(0x4)", "Success(0x5)") : line.replace("( 4", "( 5"));
  const overlap = [...complete.slice(0, -2), ...other.slice(0, -2), ...complete.slice(-2), ...other.slice(-2)];
  assert.deepEqual(await checkClosingDrains(overlap, two), two);
  await assert.rejects(checkClosingDrains([...complete.slice(0, -1), ...complete], two), /reused a socket before closing it/);
  await assert.rejects(checkClosingDrains([...complete.slice(0, -1), ...other], two), /lacks a completed socket close on connection 1/);
  await assert.rejects(checkClosingDrains(complete, two), /accepted 1 of 2/);
  for (const [lines, why] of [
    [[accept, first, write(), shutdown, one, rest, read("[sync] --> Failure(0x68)"), eof, close], /read a fatal socket error/],
    [[accept, first, write(), one, rest, shutdown, eof, close], /did not shut its write side.*before draining/],
    [[accept, first, write(), shutdown.replace(", 1 )", ", 0 )"), one, rest, eof, close], /saw EOF before draining/],
    [[accept, first, write(), shutdown.replace("Success(0x0)", "Failure(0x9)"), one, rest, eof, close], /saw EOF before draining/],
    [[accept, first, write(), shutdown, read("[sync] --> Success(1)", 8, 1), rest, eof, close], /did not read one byte directly/],
    [[accept, first, write(), shutdown, read("[sync] --> Success(1)", 4, 2), rest, eof, close], /did not read one byte directly/],
    [[accept, first, write(), shutdown, one, eof, close], /saw EOF before draining/],
    [[accept, first, write(), shutdown, one, rest, close], /closed before the drain reached EOF/],
    [[accept, first, write(), shutdown, one, rest, write(), eof, close], /attempted a write after shutdown/],
    [[accept, data, write(), shutdown, one, rest, eof, close], /attempted a reply before reading any queued bytes/],
    [[accept, first, write(), shutdown, one, read("[sync] --> Success(4096)", 4, 4097), eof, close], /read outside the bounded drain/],
  ]) {
    assert.ok(why instanceof RegExp && Array.isArray(lines));
    await assert.rejects(checkClosingDrains(lines, plan), why);
  }
});

test("the upload cap counts the inclusive connection polls, not elapsed reactor turns", () => {
  const task = "tokio::runtime::task::raw::poll::<corten::deadline::Keeps<<corten::app::OwnConnection>::serve<T>>>";
  const edge = `cfn=${task}`;
  const run = "fn=<tokio::runtime::scheduler::current_thread::Context>::run_task";
  const conn = "<corten::h1::Conn<Socket>>";
  const timer = ["cfn=corten::h1::timer", "calls=2 0 ", "0 350"];
  // The timer and the last write are made under the poll, as in a real serving profile.
  const profileOf = (writer = 2000) => [
    "thread: 1", "events: Ir", run, edge, "calls=12 0 ", `0 ${50101 + writer}`, "0 100",
    "cfn=<tokio::runtime::time::Driver>::park_internal", "calls=11 0 ", "0 8400",
    `fn=${task}`, "0 1000", "cfn=corten::h1::serve_with_readiness<T>", "calls=12 0 ", `0 ${49101 + writer}`,
    "fn=corten::h1::serve_with_readiness<T>", "0 48751",
    `cfn=${conn}::poll_quiet`, "calls=2 0 ", "0 350", `cfn=${conn}::unavailable`, "calls=2 0 ", `0 ${writer}`,
    `fn=${conn}::poll_quiet`, ...timer,
    `fn=${conn}::unavailable`, `cfn=${conn}::write_last`, "calls=2 0 ", `0 ${writer}`,
    "fn=corten::h1::timer", "0 350", `fn=${conn}::write_last`, `0 ${writer}`,
    "fn=<tokio::runtime::time::Driver>::park_internal", "0 8400", `totals: ${67900 + writer}`, "",
  ].join("\n");
  const profile = profileOf();
  const sample = { instructions: 52101, serving: 69900, polls: 12, armed: 2, fired: 2 };
  assert.deepEqual(discardTask(profile, 2), sample);
  const slower = profile.replace("calls=11", "calls=16").replaceAll("8400", "12300").replace("69900", "73800");
  assert.deepEqual(discardTask(slower, 2), { ...sample, serving: 73800 });
  // A dearer last write, charged through every caller, raises the figure by its cost.
  assert.deepEqual(discardTask(profileOf(2300), 2), { ...sample, instructions: 52401, serving: 70200 });
  const writer = `fn=${conn}::write_last\n0 2000`;
  for (const [before, after] of [
    ["thread: 1", "thread: 2"], ["events: Ir", "events: Dr"], [edge, "cfn=other"],
    [edge, edge + "\ncalls=12 0\n0 100\n" + edge], ["OwnConnection", "OtherConnection"],
    ["calls=12", "calls=11"], ["calls=12", "calls=13"], ["cfn=corten::h1::timer\ncalls=2 ", "cfn=corten::h1::timer\ncalls=1 "],
    [`cfn=${conn}::write_last`, `cfn=${conn}::write_other`], ["0 52101", "0 0"], ["0 52101", "0 70001"], ["0 52101", "0 52101 extra"],
    // The writer costs more but its callers do not: the profile does not add up.
    [writer, `fn=${conn}::write_last\n0 2300`],
    // The last write, or the timer, made by the scheduler beside the poll.
    [`fn=${conn}::unavailable\ncfn=${conn}::write_last\ncalls=2 0 \n0 2000`, `fn=${conn}::unavailable\n0 2000\n${run}\ncfn=${conn}::write_last\ncalls=2 0 \n0 2000`],
    [`fn=${conn}::poll_quiet\n${timer.join("\n")}`, `fn=${conn}::poll_quiet\n0 350\n${run}\n${timer.join("\n")}`],
    // A caller of the writer that the scheduler also calls.
    [run, `${run}\ncfn=${conn}::unavailable\ncalls=1 0 \n0 10`],
  ]) {
    assert.ok(profile.includes(before), before);
    assert.throws(() => discardTask(profile.replace(before, after), 2), /upload discard/, after);
  }
  // The shape of the earlier positive: the timer and writer are siblings of the poll, outside it.
  const siblings = [
    "thread: 1", "events: Ir", run, edge, "calls=12 0 ", "0 52101", "0 100", ...timer,
    `cfn=${conn}::write_last`, "calls=2 0 ", "0 2000", `fn=${task}`, "0 52101",
    "fn=corten::h1::timer", "0 350", `fn=${conn}::write_last`, "0 2000", "totals: 70000", "",
  ].join("\n");
  assert.throws(() => discardTask(siblings, 2), /outside the connection task's polls/);
  assert.throws(() => discardTask(siblings.replace("0 2000\nfn=", "0 2300\nfn=").replace(`write_last\n0 2000`, `write_last\n0 2300`), 2), /outside the connection task's polls/);
});

test("only the staged discard requires would-block before each head and whole discard reads", async () => {
  const plan = { head: 37, first: 1, tail: 4096, connections: 1 };
  const miss = read("[sync] --> Failure(0xb)");
  const whole = [accept, miss, data, write(`[sync] --> Success(${CONTINUE.length})`),
    read("[sync] --> Success(1)"), read("[sync] --> Success(4096)"), write(), close];
  assert.deepEqual(await checkDiscardReads([...whole, ...whole], { ...plan, connections: 2 }, true), { ...plan, connections: 2 });
  for (const rows of [whole.toSpliced(1, 1), whole.toSpliced(1, 0, miss), whole.toSpliced(5, 0, miss),
    whole.with(1, read("[sync] --> Failure(0xb)", 7)), whole.toSpliced(5, 1, read("[sync] --> Success(2048)"), read("[sync] --> Success(2048)", 4, 2048))]) {
    await assert.rejects(checkDiscardReads(rows, plan, true), /wait for the head|unexpected staged read/);
  }
  await assert.rejects(checkDiscardReads([...whole, ...whole.toSpliced(1, 1)], { ...plan, connections: 2 }, true), /connection 2/);
});

test("the staged discard sends each reply once, without a split or a retried send", async () => {
  const plan = { head: 37, first: 1, tail: 4096, connections: 1 };
  const two = { ...plan, connections: 2 };
  const whole = [accept, read("[sync] --> Failure(0xb)"), data, write(`[sync] --> Success(${CONTINUE.length})`),
    read("[sync] --> Success(1)"), read("[sync] --> Success(4096)"), write("[sync] --> Success(0x91)"), close];
  const splitInterim = whole.toSpliced(3, 1, write("[sync] --> Success(1)"), write(`[sync] --> Success(${CONTINUE.length - 1})`));
  const splitFinal = whole.toSpliced(6, 1, write("[sync] --> Success(0x1)"), write("[sync] --> Success(0x90)"));
  const retriedInterim = whole.toSpliced(3, 0, write("[sync] --> Failure(0xb)"));
  const retriedFinal = whole.toSpliced(6, 0, write("[sync] --> Failure(0xb)"));
  for (const [rows, why] of [[splitInterim, /interim reply in more than one attempt/], [retriedInterim, /interim reply in more than one attempt/],
    [splitFinal, /final reply in more than one attempt/], [retriedFinal, /final reply in more than one attempt/]]) {
    assert.ok(Array.isArray(rows) && why instanceof RegExp);
    await assert.rejects(checkDiscardReads(rows, plan, true), why);
    // One socket of a window that sends the other in one piece still refuses the window.
    await assert.rejects(checkDiscardReads([...whole, ...rows], two, true), /on connection 2/);
    // Outside the staged instruction window, how a reply was sent is not checked.
    const unstaged = rows.toSpliced(1, 1);
    assert.deepEqual(await checkDiscardReads(unstaged, plan), plan);
  }
  assert.deepEqual(await checkDiscardReads([...whole, ...whole], two, true), two);
});

test("the live upload holds each head for its accepted socket's first would-block read", async (t) => {
  const dir = mkdtempSync(join(tmpdir(), "discard-reads-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const path = join(dir, "trace");
  const miss = read("[sync] --> Failure(0xb)");
  writeFileSync(path, [accept, miss, data, close, accept, read("[sync] --> Failure(0xb)", 7), ""].join("\n"));
  const live = followReads(path, true, "upload");
  try {
    await assert.rejects(live.beforeHead(2, AbortSignal.timeout(25)), /aborted/);
    appendFileSync(path, miss + "\n");
    await live.beforeHead(2, AbortSignal.timeout(500));
  } finally {
    live.close();
  }
});

test("the discard trace binds the interim, separate first byte, cap and final reply to each socket", async () => {
  const plan = { head: 37, first: 1, tail: 4097, connections: 1 };
  const continued = write(`[sync] --> Success(${CONTINUE.length})`);
  const app = read("[sync] --> Success(1)");
  const part = read("[sync] --> Success(4096)");
  const last = read("[sync] --> Success(1)", 4, 1);
  const again = { ...plan, connections: 2 };
  const complete = [accept, data, continued, app, part, last, write(), close];
  assert.deepEqual(await checkDiscardReads(complete, plan), plan);
  assert.deepEqual(await checkDiscardReads([accept, data, continued, app, part, read("[sync] --> Failure(0xb)", 4, 1), last, write(), close], plan), plan);
  assert.deepEqual(await checkDiscardReads([...complete, ...complete], again), again);
  const other = complete.map((line, i) => i === 0 ? line.replace("Success(0x4)", "Success(0x5)") : line.replace("( 4", "( 5"));
  const overlap = [...complete.slice(0, -1), other[0]];
  assert.deepEqual(await checkDiscardReads([...overlap, close, ...other.slice(1)], again), again);
  await assert.rejects(checkDiscardReads([...overlap, read("[sync] --> Failure(0xb)", 4, 1), close, ...other.slice(1)], again), /outside the bounded discard on connection 1/);
  await assert.rejects(checkDiscardReads([...overlap, ...other.slice(1)], again), /lacks a completed socket close on connection 1/);
  await assert.rejects(checkDiscardReads([...complete, ...complete], plan), /extra accept/);
  await assert.rejects(checkDiscardReads(complete, again), /accepted 1 of 2/);
  await assert.rejects(checkDiscardReads([...complete, ...complete.slice(0, -2)], again), /lacks a complete discard and later reply on connection 2/);
  for (const [lines, why] of [
    [[accept, data, continued, app, part, read("[sync] --> Failure(0x68)", 4, 1), last, write(), close], /read a fatal socket error/],
    [[accept, data, continued, app, part, read("[sync] --> Failure(0xb)", 4, 2), last, write(), close], /outside the bounded discard/],
    [[accept, data, continued, app, part, last, read("[sync] --> Failure(0xb)"), write(), close], /outside the bounded discard/],
    [[accept, data, continued, app, part, last, write(), eof, close], /outside the bounded discard/],
    [[accept, data, continued, eof, app, part, last, write()], /saw EOF before the final reply/],
    [[accept, data, continued, app, part, write("[sync] --> Failure(0xb)"), last, write()], /attempted the final reply before the cap/],
    [[accept, data, continued, app, part, read("[sync] --> Success(1)", 8, 1), write()], /attempted the final reply before the cap/],
    [[accept, data, continued, app, part, read("[sync] --> Success(1)", 4, 2), write()], /outside the bounded discard/],
    [[accept, data, app, continued, part, last, write()], /separate app-byte read after the interim reply/],
    [[accept, data, continued, read("[sync] --> Success(2)"), part, last, write()], /separate app-byte read/],
    [[accept, continued, data, app, part, last, write()], /attempted the interim reply before the head/],
    [[accept, data, write(`[sync] --> Success(${CONTINUE.length + 1})`), app, part, last, write()], /more than the interim reply/],
  ]) {
    assert.ok(why instanceof RegExp && Array.isArray(lines));
    await assert.rejects(checkDiscardReads(lines, plan), why);
  }
});

test("each idle feed waits after writing, reads FIN and closes before descriptor reuse", async () => {
  const park = "SYSCALL[7,1](232) sys_epoll_wait ( 3, 0xabc, 1024, 12000 ) --> [async] ...";
  const wake = "SYSCALL[7,1](232) ... [async] --> Success(0x1)";
  const notify = "SYSCALL[7,1](1) sys_write ( 8, 0x123, 8 ) [sync] --> Success(8)";
  const blocked = read("[sync] --> Failure(0xb)");
  const head = [accept, blocked, park, wake, park, wake, data];
  const waiting = [...head, notify, write(), park, wake, park];
  const good = [...waiting, wake, eof, close];
  const noWake = [...head, write(), park, wake, eof, close];
  assert.deepEqual(await checkFeedClose([...good, ...good], 37, 2), { requestBytes: 37, connections: 2, sequence: "idle-feed-fin/v2" });
  assert.deepEqual(await checkFeedClose(noWake, 37, 1), { requestBytes: 37, connections: 1, sequence: "idle-feed-fin/v2" });
  await assert.rejects(checkFeedClose([...good, ...noWake], 37, 2), /idle feed/);
  await assert.rejects(checkFeedClose([...head, notify, write(), park, wake, eof, close], 37, 1), /idle feed/);
  await assert.rejects(checkFeedClose([...head, notify.replace("Success(8)", "Failure(0x5)"), write(), park, wake, eof, close], 37, 1), /idle feed/);
  await assert.rejects(checkFeedClose([...head, notify, write(), park, wake, park, wake, park, wake, eof, close], 37, 1), /idle feed/);
  // Every connection has the same choice, even when one without the wake takes the wake's turns.
  await assert.rejects(checkFeedClose([...good, ...head, write(), park, wake, park, wake, eof, close], 37, 2), /idle feed/);
  // A wake that finishes on a later line is matched to its own call, and nothing runs in between.
  const parked = notify.replace("[sync] --> Success(8)", "--> [async] ...");
  const finished = "SYSCALL[7,1](1) ... [async] --> Success(0x8)";
  const later = (/** @type {string[]} */ ...rows) => [...head, parked, ...rows, write(), park, wake, park, wake, eof, close];
  await checkFeedClose(later(finished), 37, 1);
  for (const rows of [[], [finished.replace("(1)", "(999)")], [finished.replace("(1)", "(999)"), finished], [finished.replace("7,1", "7,2")], [finished.replace("0x8", "0x4")], [notify.replace("sys_write", "sys_read")]]) {
    await assert.rejects(checkFeedClose(later(...rows), 37, 1), /idle feed/);
  }
  // A second write that is not the answer's fails, whichever call makes it.
  for (const extra of ["sys_writev ( 8, 0x123, 1 )", "sys_sendto ( 8, 0x123, 8, 0, 0x0, 0 )", "sys_sendmsg ( 8, 0x123, 0 )"]) {
    const row = `SYSCALL[7,1](20) ${extra} [sync] --> Success(8)`;
    await assert.rejects(checkFeedClose([...head, row, write(), park, wake, eof, close], 37, 1), /idle feed/);
    await assert.rejects(checkFeedClose([...head, notify, row, write(), park, wake, park, wake, eof, close], 37, 1), /idle feed/);
  }
  // Told to stop after the last close, the process writes to its signal pipe and its log. Before
  // another connection the same writes fail.
  const stop = ["SYSCALL[7,1](232) sys_epoll_wait ( 3, 0xabc, 1024, -1 ) --> [async] ...",
    "SYSCALL[7,1](232) ... [async] --> Failure(0x4)",
    "SYSCALL[7,1](44) sys_sendto ( 7, 0x123, 1, 16384, 0x0, 0 ) --> [async] ...",
    "SYSCALL[7,1](44) ... [async] --> Success(0x1)",
    "SYSCALL[7,1](1) sys_write ( 1, 0x123, 56 ) --> [async] ...",
    "SYSCALL[7,1](1) ... [async] --> Success(0x38)"];
  for (const one of [good, noWake]) {
    await checkFeedClose([...one, ...stop], 37, 1);
    await assert.rejects(checkFeedClose([...one, ...stop, ...one], 37, 2), /idle feed/);
    await assert.rejects(checkFeedClose([...one, notify, ...one], 37, 2), /idle feed/);
  }
  // The wake is the whole eight bytes, to a descriptor that is not the reactor, listener or socket.
  const listener = /** @type {RegExpExecArray} */ (/accept4? *\( *(\d+)/.exec(accept))[1];
  for (const bad of [notify.replace(", 8 )", ", 4 )").replace("(8)", "(4)"), notify.replace("0x123, 8 )", "0x123, 4 )"),
    notify.replace("( 8", "( 3"), notify.replace("( 8", "( " + listener), notify.replace("( 8", "( 4")]) {
    assert.notEqual(bad, notify);
    for (const turns of [[park, wake], [park, wake, park, wake]]) {
      await assert.rejects(checkFeedClose([...head, bad, write(), ...turns, eof, close], 37, 1), /idle feed/);
    }
  }
  for (const bad of [good.slice(0, -1), [accept, ...good.slice(6)], [...head, park, wake, write(), eof, close],
    [...waiting, eof, wake, close], [...waiting, wake, blocked, eof, close],
    [...waiting, wake, eof, write(), close], [...waiting, wake, accept, eof, close],
    ...[data, write(), eof, close].map(line => good.map(row => row === line ? row.replace("( 4", "( 8") : row)),
    ...[read("[sync] --> Failure(0x68)"), read("[sync] --> Success(0x0)", 4, 0), data].map(row => [...good.slice(0, -2), row, close])]) {
    await assert.rejects(checkFeedClose([...good, ...bad], 37, 2), /idle feed/);
  }
  const call = "cfn=probe::feed_released\ncalls=240 0\n";
  assert.equal(feedReleases(call + call.replace("240", "1")), 241);
  assert.equal(feedReleases(call.replace("cfn=", "fn=") + call.replace("released", "released_late")), 0);
});

test("idle feed FIN waits for the entire opening chunk and the accepted socket's reactor wait", async (t) => {
  const dir = mkdtempSync(join(tmpdir(), "feed-trace-"));
  const path = join(dir, "log");
  writeFileSync(path, "");
  const name = "idle-feed-own";
  const bytes = answer(name).toString().replace("date: -", "date: Sun, 13 Dec 2026 16:20:50 GMT");
  const park = "SYSCALL[7,1](232) sys_epoll_wait ( 3, 0xabc, 1024, 12000 ) --> [async] ...";
  const wake = "SYSCALL[7,1](232) ... [async] --> Success(0x1)";
  const notify = "SYSCALL[7,1](1) sys_write ( 8, 0x123, 8 ) [sync] --> Success(8)";
  let ended = false;
  const server = net.createServer({ allowHalfOpen: true }, socket => {
    appendFileSync(path, [accept, read("[sync] --> Failure(0xb)"), park, wake, park, ""].join("\n"));
    socket.once("end", () => {
      ended = true;
      appendFileSync(path, [wake, eof, close, ""].join("\n"));
      socket.end();
    });
    socket.once("data", async () => {
      socket.write(bytes.slice(0, -1));
      await sleep(20);
      assert.equal(ended, false);
      socket.write(bytes.slice(-1));
      appendFileSync(path, [wake, read("[sync] --> Success(" + n + ")"), notify, write("[sync] --> Success(" + bytes.length + ")"), park, wake, ""].join("\n"));
      await sleep(20);
      assert.equal(ended, false);
      appendFileSync(path, park + "\n");
    });
  });
  t.after(() => { server.close(); steps.close(); rmSync(dir, { recursive: true }); });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const { port } = /** @type {net.AddressInfo} */ (server.address());
  const n = cases[name].request(port).length;
  const steps = followFeeds(path, n);
  assert.deepEqual(await sendEach(name, port, 1, 2000, { feedSteps: steps }), answer(name));
  assert.equal(ended, true);
});

test("each serial accepted socket reads the whole request and EOF before replying", async () => {
  const two = { ...plan, connections: 2 };
  const lines = [accept, read("[sync] --> Failure(0xb)"), read("[sync] --> Success(17)"), read("[sync] --> Success(20)"),
    write(undefined, 8), read("--> [async] ..."), "SYSCALL[7,2](45) ... [async] --> Success(0x19)", "SYSCALL[7,1](45) ... [async] --> Success(0x0)",
    write("--> [async] ..."), "SYSCALL[7,1](20) ... [async] --> Success(0x2)", close,
    accept, data, eof, write("[sync] --> Failure(0xb)"), write(), close];
  assert.deepEqual(await checkFinReplies(lines, two), two);
  await assert.rejects(checkFinReplies(lines, plan), /more than 1 connections/);
  await assert.rejects(checkFinReplies(lines.slice(-6), two), /accepted 1 of 2/);
});

test("the HTTP reply alone, a failed read, a zero-length read, and another socket cannot prove EOF", async () => {
  for (const fake of [undefined, read("[sync] --> Failure(0xb)"), read("[sync] --> Success(0x0)", 4, 0),
    read("[sync] --> Success(0x0)", 4, 4096, 2), read("[sync] --> Success(0x0)", 8), eof.replace("[7,1]", "[7,2]")]) {
    await assert.rejects(checkFinReplies([accept, data, ...(fake ? [fake] : []), write(), close], plan), /write before EOF/);
  }
  await assert.rejects(checkFinReplies([accept, data, write("[sync] --> Failure(0xb)"), eof, write(), close], plan), /write before EOF/);
  await assert.rejects(checkFinReplies([accept, eof, write(), close], plan), /before the complete request/);
  await assert.rejects(checkFinReplies([accept, data, eof, data, write(), close], plan), /unexpected request bytes/);
});

test("a failed or unrelated write does not complete the proof, even when the descriptor is reused", async () => {
  for (const notAReply of [write(undefined, 8), write("[sync] --> Failure(0xb)"), write("[sync] --> Success(0x0)"), write("--> [async] ...")]) {
    await assert.rejects(checkFinReplies([accept, data, eof, notAReply, close, accept, data, eof, write(), close], { ...plan, connections: 2 }), /lacks EOF followed by a reply on connection 1/);
  }
  await assert.rejects(checkFinReplies([accept, data, eof, close, write()], plan), /lacks EOF followed by a reply/);
});

test("a fatal read on the accepted socket cannot be followed by a clean FIN witness", async () => {
  const reset = read("[sync] --> Failure(0x68)");
  await assert.rejects(checkFinReplies([accept, data, reset, eof, write(), close], plan), /read a socket error/);
});

test("the live trace waits for a complete successful receive on the accepted descriptor", async () => {
  const dir = mkdtempSync(join(tmpdir(), "split-reads-"));
  const path = join(dir, "trace");
  writeFileSync(path, "SYSCALL[7,1](288) sys_accept4 ( 3, 0x10, 0x20, 526336 ) [sync] --> Success(0xa)\n" +
    "SYSCALL[7,1](45) sys_recvfrom ( 8, 0x20, 128, 0, 0x0, 0x0 ) [sync] --> Success(0x1)\n" +
    "SYSCALL[7,1](45) sys_recvfrom ( 10, 0x20, 128, 0, 0x0, 0x0 ) --> [async] ...\nSYSCALL[7,1](45) ... [async] --> Success(0x");
  const reads = followReads(path);
  try {
    const waiting = reads.through(37, 1000);
    appendFileSync(path, "25)\n");
    await waiting;
    await assert.rejects(reads.through(38, 10), /read 37 bytes, expected 38/);
    await assert.rejects(reads.through(36, 10), /across the split/);
  } finally {
    reads.close();
    rmSync(dir, { recursive: true });
  }
});

test("reset-own holds each request until the serving thread's second blocked epoll_wait", async (t) => {
  const dir = mkdtempSync(join(tmpdir(), "reset-park-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const path = join(dir, "trace");
  const accept = "SYSCALL[7,1](288) sys_accept4 ( 3, 0x10, 0x20, 526336 ) [sync] --> Success(0x4)";
  const miss = "SYSCALL[7,1](45) sys_recvfrom ( 4, 0x123, 2560, 0, 0x0, 0x0 ) [sync] --> Failure(0xb)";
  const wait = (thread, timeout) => `SYSCALL[7,${thread}](232) sys_epoll_wait ( 5, 0x1, 1024, ${timeout} ) --> [async] ...`;
  const done = "SYSCALL[7,1](232) ... [async] --> Success(0x1)";
  assert.ok(blockedPoll(wait(1, -1)) && blockedPoll(wait(1, "0xffffffff")) && blockedPoll(wait(1, "0xffffffffffffffff")));
  for (const line of [wait(2, -1), wait(1, 0), wait(1, 10), done,
    "SYSCALL[7,1](232) sys_epoll_wait ( 5, 0x1, 1024, -1 )[sync] --> Success(0x1)"]) assert.equal(blockedPoll(line), false, line);
  // Other threads' waits, a zero-timeout poll and results do not release the request.
  writeFileSync(path, [accept, miss, wait(2, -1), wait(1, 0), done, wait(1, -1), done, wait(3, -1), ""].join("\n"));
  const reads = followReads(path, true, "reset");
  try {
    await assert.rejects(reads.beforeHead(1, AbortSignal.timeout(50)), /aborted/);
    appendFileSync(path, wait(1, -1) + "\n");
    await reads.beforeHead(1, AbortSignal.timeout(500));
  } finally { reads.close(); }
});

test("reset evidence requires ECONNRESET on the accepted socket after the request", async (t) => {
  const dir = mkdtempSync(join(tmpdir(), "reset-reads-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const path = join(dir, "trace");
  const accept = "SYSCALL[7,1](288) sys_accept4 ( 3, 0x10, 0x20, 526336 ) [sync] --> Success(0x4)";
  const recv = (result, fd = 4, size = 128) => `SYSCALL[7,1](45) sys_recvfrom ( ${fd}, 0x123, ${size}, 0, 0x0, 0x0 ) [sync] --> ${result}`;
  const shut = "SYSCALL[7,1](48) sys_shutdown ( 4, 1 ) [sync] --> Success(0x0)";
  const close = "SYSCALL[7,1](3) sys_close ( 4 ) [sync] --> Success(0x0)";
  const reset = recv("Failure(0x68)");
  const whole = recv("Success(0x4)");
  for (const [label, ok, body] of [
    ["reset", true, [whole, recv("Failure(0xb)"), reset]],
    ["EOF", false, [whole, recv("Success(0x0)")]],
    ["other descriptor", false, [whole, recv("Failure(0x68)", 8)]],
    ["timeout", false, [whole, recv("Failure(0x6e)")]],
    ["missing", false, [whole]],
    ["malformed errno", false, [whole, recv("Failure(0x68not-an-errno)")]],
    ["impossible length", false, [recv("Success(0x4)", 4, 1), reset]],
    ["EOF before reset", false, [whole, recv("Success(0x0)"), reset]],
    ["shut-write before reset", false, [whole, shut, reset]],
  ]) await t.test(label, async () => {
    writeFileSync(path, [accept, ...body, close, ""].join("\n"));
    const reads = followReads(path, true, "reset");
    try {
      const observed = reads.resetClosed(1, 4, AbortSignal.timeout(500));
      if (ok) {
        await observed;
        await assert.rejects(reads.resetClosed(1, 5, AbortSignal.timeout(500)), /does not prove a reset/);
      } else await assert.rejects(observed, label === "malformed errno" ? /malformed syscall result/ : /does not prove a reset/);
    } finally { reads.close(); }
  });
});

test("reset-own evidence requires the parked serving-thread sequence", async () => {
  const success = (n) => `Success(0x${n.toString(16)})`;
  const failure = (n) => `Failure(0x${(-n).toString(16)})`;
  const sync = (nr, name, args, result) => `SYSCALL[1,1](${nr}) sys_${name} ( ${args} )[sync] --> ${result >= 0 ? success(result) : failure(result)}`;
  const asyncCall = (nr, name, args, result) => [
    `SYSCALL[1,1](${nr}) sys_${name} ( ${args} ) --> [async] ...`,
    `SYSCALL[1,1](${nr}) ... [async] --> ${result >= 0 ? success(result) : failure(result)}`,
  ];
  const poll = () => asyncCall(232, "epoll_wait", "3, 0x1, 1024, -1", 1);
  const lines = [
    ...asyncCall(288, "accept4", "9, 0x1, 0x1, 526336", 10),
    sync(233, "epoll_ctl", "5, EPOLL_CTL_DEL, 10, 0x1", 0),
    sync(54, "setsockopt", "10, 6, 1, 0x1, 4", 0),
    ...asyncCall(288, "accept4", "9, 0x1, 0x1, 526336", -11),
    ...asyncCall(45, "recvfrom", "10, 0x1, 2560, 0, 0x0, 0x0", -11),
    ...poll(), ...poll(),
    ...asyncCall(45, "recvfrom", "10, 0x1, 2560, 0, 0x0, 0x0", 58),
    ...asyncCall(44, "sendto", "10, 0x1, 317, 16384, 0x0, 0", 317),
    ...poll(),
    ...asyncCall(45, "recvfrom", "10, 0x1, 2501, 0, 0x0, 0x0", -104),
    ...asyncCall(48, "shutdown", "10, 1", -107),
    sync(233, "epoll_ctl", "5, EPOLL_CTL_MOD, 10, 0x0", 0),
    sync(3, "close", "10", 0),
  ];
  const receipt = await checkResetOwnTrace(lines, { requestBytes: 58, connections: 1 });
  assert.equal(receipt.sequence, RESET_OWN_SEQUENCE);
  await assert.rejects(checkResetOwnTrace(lines.toSpliced(8, 2), { requestBytes: 58, connections: 1 }), /reset-own trace/);
});

test("reads may divide a piece but never cross a cut or omit a request", async () => {
  const reads = (/** @type {number[]} */ sizes) => ["SYSCALL[7,1](288) sys_accept4 ( 3, 0x123, 0x234, 526336 ) [sync] --> Success(0x4)", ...sizes.flatMap((n) => [
    "SYSCALL[7,1](45) sys_recvfrom ( 4, 0x123, 128, 0, 0x0, 0x0 ) --> [async] ...",
    `SYSCALL[7,1](45) ... [async] --> Success(0x${n.toString(16)})`,
  ])];
  await checkSplitReads(reads([2, 1, 2, 3, 2]), [3, 5], 2);
  await assert.rejects(checkSplitReads(reads([4, 1]), [3, 5], 1), /across the split at 3/);
  await assert.rejects(checkSplitReads(reads([3]), [3, 5], 1), /0 of 1/);
});

test("post-body evidence binds a read behind the head to every serial socket", async () => {
  const accept = "SYSCALL[7,1](288) sys_accept4 ( 3, 0x123, 0x234, 526336 ) [sync] --> Success(0x4)";
  const recv = (/** @type {number} */ n, fd = 4) => `SYSCALL[7,1](45) sys_recvfrom ( ${fd}, 0x123, 128, 0, 0x0, 0x0 ) [sync] --> Success(0x${n.toString(16)})`;
  const trace = (...sizes) => [accept, recv(7, 8), ...sizes.map((n) => recv(n))];
  const plan = { head: 4, bodyEnd: 8, end: 13, connections: 2 };
  // The accepted descriptor can be reused after the first connection ends.
  assert.deepEqual(await checkPostReads([...trace(2, 2, 1, 8), ...trace(4, 9)], plan), { head: 4, end: 13, starts: [1, 0] });
  await assert.rejects(checkPostReads([...trace(5, 8), ...trace(4, 9)], plan), /crosses the planned cut on connection 1/);
  await assert.rejects(checkPostReads([...trace(4, 4, 5), ...trace(4, 9)], plan), /through the tail of connection 1/);
  await assert.rejects(checkPostReads([...trace(4, 8), ...trace(4, 9)], plan), /through the tail of connection 1/);
  await assert.rejects(checkPostReads([...trace(4, 9), ...trace(4, 10)], plan), /crosses the planned cut on connection 2/);
  await assert.rejects(checkPostReads(trace(4, 9), plan), /accepted 1 of 2/);
  await assert.rejects(checkPostReads([...trace(4, 9), ...trace(4, 9), ...trace(4, 9)], plan), /more than 2 connections/);
});

test("a held FIN needs the first post-shutdown read to wait and the same socket to read EOF", async () => {
  const accept = "SYSCALL[7,1](288) sys_accept4 ( 3, 0x1, 0x2, 526336 ) [sync] --> Success(0x4)";
  const shut = "SYSCALL[7,1](48) sys_shutdown ( 4, 1 ) [sync] --> Success(0x0)";
  const recv = (/** @type {string} */ result, size = 128, fd = 4) => `SYSCALL[7,1](45) sys_recvfrom ( ${fd}, 0x1, ${size}, 0, 0x0, 0x0 ) [sync] --> ${result}`;
  const ready = [accept, recv("Success(0x4)"), recv("Success(0x9)")];
  const waiting = recv("Failure(0xb)", 1);
  const eof = recv("Success(0x0)");
  const closed = "SYSCALL[7,1](3) sys_close ( 4 ) [sync] --> Success(0x0)";
  const reuse = "SYSCALL[7,1](41) sys_socket ( 2, 1, 0 ) [sync] --> Success(0x4)";
  const plan = { head: 4, bodyEnd: 8, end: 13, connections: 2, heldFin: true };
  const good = [...ready, shut, waiting, eof, closed];
  assert.deepEqual(await checkPostReads([...good, reuse, recv("Success(0x1)"), ...good], plan),
    { head: 4, end: 13, starts: [0, 0], close: POST_CLOSE_SEQUENCE, drained: 2 });
  for (const bad of [
    [...ready, waiting, shut, eof, closed],
    [...ready, shut.replace("4, 1", "8, 1"), waiting, eof, closed],
    [...ready, shut, recv("Failure(0xb)", 1, 8), eof, closed],
    [...ready, shut, recv("Success(0x0)", 1), waiting, closed],
    [...ready, shut, waiting, closed],
    [...ready, shut, waiting, closed, reuse, shut, eof, closed],
    [...ready, shut, waiting, recv("Success(0x0)", 0), closed],
    [...ready, shut, waiting, eof, closed.replace("4 )", "8 )")],
  ]) {
    await assert.rejects(checkPostReads([...good, ...bad], plan), /waiting read and then FIN on connection 2/);
  }
  const dir = mkdtempSync(join(tmpdir(), "post-close-"));
  const path = join(dir, "trace");
  writeFileSync(path, ready.slice(0, 2).join("\n") + "\n");
  const live = followReads(path, true, true);
  try {
    await live.through(4, 100);
    appendFileSync(path, [ready[2], shut, waiting].join("\n"));
    const expired = (/** @type {Error} */ error) => ["AbortError", "TimeoutError"].includes(error.name);
    await assert.rejects(live.waitingForFin(1, AbortSignal.timeout(12)), expired);
    appendFileSync(path, "\n");
    await live.waitingForFin(1, AbortSignal.timeout(100));
    appendFileSync(path, eof + "\n");
    await assert.rejects(live.drained(1, AbortSignal.timeout(12)), expired);
    appendFileSync(path, closed + "\n");
    await live.drained(1, AbortSignal.timeout(100));
    await assert.rejects(live.waitingForFin(2, AbortSignal.timeout(12)), expired);
  } finally {
    live.close();
    rmSync(dir, { recursive: true });
  }
});

test("standalone refusal counts need a serving reactor turn before EOF, on every serial socket", async () => {
  const accept = "SYSCALL[7,1](288) sys_accept4 ( 3, 0x1, 0x2, 526336 ) [sync] --> Success(0x4)";
  const read = "SYSCALL[7,1](45) sys_recvfrom ( 4, 0x1, 128, 0, 0x0, 0x0 ) [sync] --> Success(0x12)";
  const shut = "SYSCALL[7,1](48) sys_shutdown ( 4, 1 ) [sync] --> Success(0x0)";
  const waiting = "SYSCALL[7,1](45) sys_recvfrom ( 4, 0x1, 1, 0, 0x0, 0x0 ) [sync] --> Failure(0xb)";
  const park = "SYSCALL[7,1](232) sys_epoll_wait ( 3, 0xabc, 1024, 35 ) --> [async] ...";
  const ready = "SYSCALL[7,1](232) ... [async] --> Success(0x1)";
  const timeout = ready.replace("0x1", "0x0");
  const eof = read.replace("0x12", "0x0");
  const closed = "SYSCALL[7,1](3) sys_close ( 4 ) [sync] --> Success(0x0)";
  const request = [accept, read, shut];
  const good = [...request, waiting, park, ready, eof, closed];
  const plan = { end: 18, connections: 2 };
  const stillWaiting = waiting.replace("1, 0,", "4096, 0,");
  const twoReadyPolls = [...request, waiting, stillWaiting, park, ready.replace("0x1", "0x2"), stillWaiting, park, ready, eof, closed];
  assert.deepEqual(await checkRefusalClose([...good, ...twoReadyPolls], plan),
    { end: 18, close: REFUSAL_CLOSE_SEQUENCE, drained: 2 });
  // An observed timeout and a later completed poll do not identify what woke the reactor.
  assert.deepEqual(await checkRefusalClose([...good, ...request, waiting, park, timeout, park, ready, eof, closed], plan),
    { end: 18, close: REFUSAL_CLOSE_SEQUENCE, drained: 2 });
  for (const bad of [
    [accept, shut, waiting, park, ready, read, eof, closed],
    [...request, waiting, park, timeout, park, eof, closed],
    [...request, waiting, park, park, ready, eof, closed],
    [...request, waiting, park, eof, ready, closed],
    [...request, waiting, park, ready.replace("(232)", "(281)"), eof, closed],
    [...request, waiting, park, ready.replace("Success(0x1)", "Failure(0x4)"), eof, closed],
    [...request, waiting, park, eof, closed],
    [park, ...request, waiting, eof, closed],
    [...request, park, waiting, eof, closed],
    [...request, waiting, eof, park, closed],
    [...request, waiting, park.replace(",1]", ",2]"), eof, closed],
    [...request, waiting, park.replace("35 )", "0x0 )"), eof, closed],
    [...request, waiting.replace("( 4,", "( 9,"), park, eof, closed],
    [...request, waiting, park, eof.replace("( 4,", "( 9,"), closed],
    [...request, waiting, park, eof],
    [accept, shut, waiting, park, eof, closed],
    [...request, waiting, park, accept, eof, closed],
  ]) {
    await assert.rejects(checkRefusalClose([...good, ...bad], plan), /does not prove the request, reactor turn and FIN on connection 2/);
  }
  await assert.rejects(checkRefusalClose(good, plan), /accepted 1 of 2/);

  const dir = mkdtempSync(join(tmpdir(), "refusal-close-"));
  const trace = join(dir, "trace");
  writeFileSync(trace, [...request, waiting, park.replace("35 )", "0 )")].join("\n") + "\n");
  const live = followReads(trace, true, "parked");
  try {
    const expires = (/** @type {Error} */ error) => ["AbortError", "TimeoutError"].includes(error.name);
    await assert.rejects(live.waitingForFin(1, AbortSignal.timeout(12)), expires);
    appendFileSync(trace, park);
    await assert.rejects(live.waitingForFin(1, AbortSignal.timeout(12)), expires);
    appendFileSync(trace, "\n");
    await live.waitingForFin(1, AbortSignal.timeout(100));
    appendFileSync(trace, ready + "\n" + eof + "\n");
    await assert.rejects(live.drained(1, AbortSignal.timeout(12)), expires);
    appendFileSync(trace, closed + "\n");
    await live.drained(1, AbortSignal.timeout(100));
    appendFileSync(trace, [...request, eof, park, closed].join("\n") + "\n");
    await assert.rejects(live.waitingForFin(2, AbortSignal.timeout(100)), /does not prove a reactor turn with held FIN/);
  } finally {
    live.close();
    rmSync(dir, { recursive: true });
  }
});

test("the live post turnover holds the body until its own head is read, then records both replies", async (t) => {
  const name = "post-long-many-fields";
  const make = /** @type {typeof cases[string]} */ (cases[name]).request;
  const sockets = new Set();
  const server = net.createServer((socket) => {
    sockets.add(socket);
    socket.on("close", () => sockets.delete(socket));
    const local = make(/** @type {number} */ (socket.localPort));
    const { head } = postReadBounds(local);
    let bytes = Buffer.alloc(0);
    socket.on("data", (chunk) => {
      bytes = Buffer.concat([bytes, chunk]);
      if (bytes.length === head) {
        assert.deepEqual(bytes, local.subarray(0, head));
        server.emit("head");
      }
      if (bytes.length < local.length) return;
      assert.deepEqual(bytes, local);
      socket.end(ok("23") + ok("", "Connection: close\r\n", "431 Request Header Fields Too Large"));
    });
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  t.after(() => new Promise((resolve) => { for (const socket of sockets) socket.destroy(); server.close(resolve); }));
  const port = /** @type {net.AddressInfo} */ (server.address()).port;
  const got = await sendEach(name, port, 3, 1500, {
    async headRead() { await once(server, "head", { signal: AbortSignal.timeout(1200) }); },
  });
  assert.equal(got.latin1Slice(), (ok("23") + ok("", "Connection: close\r\n", "431 Request Header Fields Too Large")).replaceAll("date: now", "date: -"));
});

const ok = (/** @type {string} */ body, more = "", status = "200 OK") => `HTTP/1.1 ${status}\r\ncontent-length: ${body.length}\r\ndate: now\r\n${more}\r\n${body}`;

test("the live discard case keeps its writing side open, sending the tail only after an isolated first read", async (t) => {
  const name = "abandoned-upload-cap-own";
  const final = ok("", "Connection: close\r\nCache-Control: private, no-store\r\n", "503 Service Unavailable");
  const sockets = new Set();
  let complete = 0;
  const server = net.createServer({ allowHalfOpen: true }, (socket) => {
    sockets.add(socket);
    socket.on("close", () => sockets.delete(socket));
    const { head, first, tail } = abandonedUpload(/** @type {number} */ (socket.localPort), true);
    let unread = Buffer.alloc(0);
    socket.on("data", (chunk) => {
      unread = Buffer.concat([unread, chunk]);
      if (unread.length === head.length) {
        assert.deepEqual(unread, head);
        socket.write(CONTINUE);
      } else if (unread.length === head.length + 1) {
        assert.deepEqual(unread.subarray(head.length), first);
        server.emit("first");
      } else if (unread.length === head.length + first.length + tail.length) {
        assert.equal(socket.readableEnded, false);
        assert.deepEqual(unread.subarray(head.length + first.length), tail);
        complete++;
        socket.end(final);
      }
    });
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  t.after(() => new Promise((resolve) => { for (const socket of sockets) socket.destroy(); server.close(resolve); }));
  const { port } = /** @type {net.AddressInfo} */ (server.address());
  const got = await sendEach(name, port, 3, 2000, {
    async firstRead() { await once(server, "first", { signal: AbortSignal.timeout(1800) }); },
  });
  assert.equal(complete, 3);
  assert.equal(got.latin1Slice(), CONTINUE + final.replace("date: now", "date: -"));
});

test("an unfinished upload sends a real reset only after the server reads the prefix", { skip: process.platform !== "linux" }, async (t) => {
  const sockets = new Set();
  const finishes = [];
  const server = net.createServer({ allowHalfOpen: true }, (socket) => {
    sockets.add(socket);
    const { head, first } = resetUpload(/** @type {number} */ (socket.localPort));
    let received = Buffer.alloc(0);
    let code;
    finishes.push(new Promise((resolve) => socket.once("close", (hadError) => {
      sockets.delete(socket);
      resolve({ received, code, hadError });
    })));
    socket.on("error", (error) => { code = /** @type {NodeJS.ErrnoException} */ (error).code; });
    socket.on("data", (chunk) => {
      received = Buffer.concat([received, chunk]);
      if (received.equals(head)) socket.write(CONTINUE);
      if (received.equals(Buffer.concat([head, first]))) server.emit("first");
    });
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  t.after(() => new Promise((resolve) => { for (const socket of sockets) socket.destroy(); server.close(resolve); }));
  const { port } = /** @type {net.AddressInfo} */ (server.address());
  const name = "body-reset-own";
  const answer = await sendEach(name, port, 3, 2000, {
    async firstRead() { await once(server, "first", { signal: AbortSignal.timeout(1800) }); },
  });
  assert.deepEqual(answer, Buffer.from(CONTINUE));
  assert.deepEqual(await Promise.race([
    Promise.all(finishes),
    once(server, "unexpected", { signal: AbortSignal.timeout(2000) }),
  ]), Array(3).fill({ received: cases[name]?.request(port), code: "ECONNRESET", hadError: true }));
});

test("half-close and closing-drain cases send the complete request and FIN, and check the whole reply", async (t) => {
  const sockets = new Set();
  const received = [];
  let reply = "";
  const server = net.createServer({ allowHalfOpen: true }, (socket) => {
    sockets.add(socket);
    socket.on("close", () => sockets.delete(socket));
    let request = "";
    socket.on("data", (bytes) => { request += bytes.latin1Slice(); });
    socket.on("end", () => {
      received.push(request);
      socket.end(reply);
    });
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  t.after(() => {
    for (const socket of sockets) socket.destroy();
    server.close();
  });
  const { port } = /** @type {net.AddressInfo} */ (server.address());
  const policy = "Cache-Control: private, no-store\r\n";
  const full = ok("", `Connection: close\r\n${policy}`, "503 Service Unavailable");
  const old = ok("", policy, "503 Service Unavailable").replace("HTTP/1.1", "HTTP/1.0");
  const successful = ok("waited", "Content-Type: text/plain; charset=utf-8\r\n");
  const closing = ok("ok", "Connection: close\r\n");
  for (const [name, answer] of [["quiet-timeout-own", full], ["quiet-timeout-10-own", old], ["half-close-reply-own", successful], ["closing-drain-own", closing]]) {
    assert.ok(name && answer);
    reply = answer;
    assert.equal((await sendEach(name, port, 1, 1500)).latin1Slice(), answer.replace("date: now", "date: -"));
    assert.equal(received.pop(), cases[name]?.request(port).latin1Slice());
  }
  reply = old;
  await assert.rejects(sendEach("quiet-timeout-own", port, 1, 1500), /not a 503/);
  reply = old.replace(policy, `Connection: close\r\n${policy}`);
  await assert.rejects(sendEach("quiet-timeout-10-own", port, 1, 1500), /unexpected Connection field/);
  reply = full.replace(policy, "");
  await assert.rejects(sendEach("quiet-timeout-own", port, 1, 1500), /Cache-Control/);
  reply = ok("x", `Connection: close\r\n${policy}`, "503 Service Unavailable");
  await assert.rejects(sendEach("quiet-timeout-own", port, 1, 1500), /not the body/);
});

/**
 * A server that answers each GET it reads with `answer(n, request)`, n counting from 0 over the
 * connection, and notes how many requests each read brought.
 * @param {(n: number, request: string) => string | null} answer null closes the connection instead
 */
async function standIn(answer) {
  /** @type {number[]} */
  const reads = [];
  const server = net.createServer((socket) => {
    let unread = "";
    let n = 0;
    socket.on("data", (chunk) => {
      unread += chunk.latin1Slice();
      const requests = unread.split("\r\n\r\n");
      unread = /** @type {string} */ (requests.pop());
      reads.push(requests.length);
      for (const request of requests) {
        const next = answer(n++, request);
        if (next === null) return void socket.destroy();
        socket.write(Buffer.from(next, "latin1"));
      }
    });
    socket.on("error", () => {});
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const port = /** @type {net.AddressInfo} */ (server.address()).port;
  return { port, reads, close: () => new Promise((resolve) => server.close(resolve)) };
}

/** `send` to a stand-in that answers as `answer` says. */
async function sending(/** @type {(n: number) => string | null} */ answer, /** @type {string} */ name, /** @type {number} */ count, depth = 1) {
  const server = await standIn(answer);
  const connection = await Connection.open(server.port);
  try {
    return { first: await send(connection, name, count, depth), reads: server.reads };
  } finally {
    connection.socket.destroy();
    await server.close();
  }
}
const total = (/** @type {number[]} */ reads) => reads.reduce((sum, read) => sum + read, 0);

test("send writes every request, one after each answer, and gives the first answer masked", async () => {
  const { first, reads } = await sending(() => ok("3"), "get", 12);
  assert.equal(total(reads), 12);
  assert.equal(Math.max(...reads), 1);
  assert.equal(String(first), "HTTP/1.1 200 OK\r\ncontent-length: 1\r\ndate: -\r\n\r\n3");
});

test("an ordinary kept count refuses an unsolicited 304 in the same read as the expected 200", async () => {
  // Deliver one exact data event, independent of how loopback might split a TCP write.
  const socket = new net.Socket();
  const connection = new Connection(socket, 8123);
  const response = send(connection, "get", 1);
  socket.emit("data", Buffer.from(ok("3") + "HTTP/1.1 304 Not Modified\r\n\r\n"));
  try {
    await assert.rejects(response, /an answer without Content-Length/);
  } finally {
    socket.destroy();
  }
});

test("the whole-file control refuses a stand-in that revalidates any tag", async () => {
  for (const name of ["static-304-identity", "static-304-zstd"]) {
    const zstd = name.endsWith("-zstd");
    const reply = answer(name).latin1Slice().replace("date: -", "date: Sun, 06 Nov 1994 08:49:37 GMT");
    let whole = answer("static-get").latin1Slice();
    if (zstd) {
      const end = whole.indexOf("\r\n\r\n") + 4;
      const encoded = zstdCompressSync(Buffer.from(whole.slice(end), "latin1"));
      whole = whole.slice(0, end)
        .replace(/content-length: \d+/, "content-length: " + encoded.length)
        .replace("etag: ", "content-encoding: zstd\r\netag: W/") + encoded.latin1Slice();
    }
    for (const ignoresValue of [true, false]) {
      const requests = [];
      const server = await standIn((_, request) => {
        requests.push(request);
        const tag = /\r\nIf-None-Match: ([^\r\n]+)/.exec(request)?.[1];
        const match = /\r\nIf-None-Match: ([^\r\n]+)/.exec(cases[name].request(0).latin1Slice())?.[1];
        return tag && (ignoresValue || tag === match) ? reply : whole;
      });
      const connection = await connect(name, server.port);
      try {
        if (ignoresValue) {
          await assert.rejects(checkFileRepresentation(connection, name, server.port), /stale.*not a 200/);
        } else {
          await checkFileRepresentation(connection, name, server.port);
          assert.deepEqual(await send(connection, name, 1), answer(name));
          await connection.finishAnswers();
        }
        assert.equal(requests.length, ignoresValue ? 2 : 3);
        for (const request of requests) assert.equal(request.includes("\r\nAccept-Encoding: zstd"), zstd);
        assert.doesNotMatch(requests[0], /\r\nIf-None-Match:/);
        assert.match(requests[1], /\r\nIf-None-Match: "stale"/);
      } finally {
        connection.socket.destroy();
        await server.close();
      }
    }
  }
});

test("only the revalidation cases read header-only 304s and a kept count refuses leftover bytes", async () => {
  for (const name of Object.keys(cases).filter((name) => cases[name].status === 304)) {
    const saved = answer(name).latin1Slice();
    const reply = saved.replace("date: -", "date: Sun, 06 Nov 1994 08:49:37 GMT");
    for (const extra of ["", reply, "HTTP/1.1 "]) {
      const server = await standIn(() => reply + extra);
      const connection = await connect(name, server.port);
      try {
        assert.equal((await send(connection, name, 1)).latin1Slice(), saved);
        if (extra) await assert.rejects(connection.finishAnswers(), /bytes after the last answer/, name);
        else await connection.finishAnswers();
      } finally {
        connection.socket.destroy();
        await server.close();
      }
    }
  }
});

test("turnover sends one request per socket and receives the bytes through server EOF", async (t) => {
  const received = [];
  let connections = 0;
  const reply = Buffer.from("HTTP/1.1 101 Switching Protocols\r\nconnection: upgrade\r\nupgrade: websocket\r\nsec-websocket-accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\ndate: now\r\n\r\n\x88\x00", "latin1");
  const live = new Set();
  let mode = "complete";
  const server = net.createServer((socket) => {
    connections += 1;
    live.add(socket);
    socket.on("error", () => {});
    socket.on("close", () => live.delete(socket));
    let request = "";
    socket.on("data", (chunk) => {
      request += chunk.latin1Slice();
      if (!request.includes("\r\n\r\n")) return;
      received.push(request);
      request = "";
      socket.write(reply.subarray(0, -1));
      setImmediate(() => {
        if (mode === "complete") socket.end(reply.subarray(-1));
        else if (mode === "short") socket.end();
        else socket.write(reply.subarray(-1));
      });
    });
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  t.after(() => new Promise((resolve) => { for (const socket of live) socket.destroy(); server.close(resolve); }));
  const { port } = /** @type {net.AddressInfo} */ (server.address());
  const got = await sendEach("switch", port, 3, 1500);
  assert.equal(connections, 3);
  assert.deepEqual(received, Array(3).fill(cases.switch?.request(port).latin1Slice()));
  assert.equal(got.latin1Slice(), reply.latin1Slice().replace("date: now", "date: -"));
  mode = "short";
  await assert.rejects(sendEach("switch", port, 1, 1500), /not the body/);
  mode = "held";
  await assert.rejects(sendEach("switch", port, 1, 150), /did not close/);
});

test("a reset turnover reads each kept answer before sending RST", async (t) => {
  let replies = 0;
  const resets = [];
  let body = "3";
  const server = net.createServer((socket) => {
    resets.push(once(socket, "close").catch((error) => error.code));
    let request = "";
    socket.on("data", (chunk) => {
      request += chunk.latin1Slice();
      if (!request.endsWith("\r\n\r\n")) return;
      assert.equal(request, cases["reset-own"]?.request(/** @type {number} */ (socket.localPort)).latin1Slice());
      replies++;
      socket.write(ok(body));
    });
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  t.after(() => new Promise((resolve) => server.close(resolve)));
  const { port } = /** @type {net.AddressInfo} */ (server.address());
  await sendEach("reset-own", port, 3, 1500);
  assert.equal(replies, 3);
  assert.deepEqual(await Promise.all(resets), Array(3).fill("ECONNRESET"));
  body = "4";
  await assert.rejects(sendEach("reset-own", port, 1, 1500), /not the body/);
});

test("a silent turnover requires clean server EOF and rejects any reply byte", async (t) => {
  const name = "unsendable-head-own";
  const received = [];
  let mode = "empty";
  const server = net.createServer((socket) => {
    socket.on("error", () => {});
    let request = "";
    socket.on("data", (chunk) => {
      request += chunk.latin1Slice();
      if (!request.includes("\r\n\r\n")) return;
      received.push(request);
      if (mode === "empty") socket.end();
      else if (mode === "partial") socket.end("H");
      else if (mode === "reset") socket.resetAndDestroy();
    });
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  t.after(() => new Promise((resolve) => server.close(resolve)));
  const { port } = /** @type {net.AddressInfo} */ (server.address());
  assert.deepEqual(await sendEach(name, port, 3, 1500), Buffer.alloc(0));
  assert.deepEqual(received, Array(3).fill(cases[name]?.request(port).latin1Slice()));
  mode = "partial";
  await assert.rejects(sendEach(name, port, 1, 1500), /expected no answer bytes/);
  mode = "reset";
  await assert.rejects(sendEach(name, port, 1, 1500), /ECONNRESET|did not close cleanly/);
  mode = "held";
  await assert.rejects(sendEach(name, port, 1, 150), /did not close/);
});

test("send writes whole batches of the depth, each after the answers to the one before", async () => {
  const { reads } = await sending(() => ok("ok"), "pipeline", 10, 4);
  assert.equal(total(reads), 8);
  assert.ok(Math.max(...reads) <= 4, `a read brought ${Math.max(...reads)} requests`);
});

test("an empty queue sampled before arrival is not a read", async () => {
  const server = await standIn(() => null);
  const connection = await Connection.open(server.port);
  try {
    connection.write(Buffer.from("abc"));
    const samples = ["0 0 bytes_received:2", "0 0 bytes_received:3", "3 0 bytes_received:3", "0 0 bytes_received:3"];
    await connection.waitForRead(async () => {
      assert.ok(samples.length, "read after the drain");
      return `ESTAB ${samples.shift()}`;
    });
    assert.deepEqual(samples, []);
  } finally {
    connection.socket.destroy();
    await server.close();
  }
});

test("the long head in pieces waits for a read before each next write", async () => {
  for (const name of ["unstaged-any-long-split", "unstaged-any-long-split-own"]) {
    const connection = new Connection(new net.Socket(), 8123);
    const writes = /** @type {Buffer[]} */ ([]);
    const readAt = /** @type {number[]} */ ([]);
    connection.write = (bytes) => { writes.push(bytes); };
    connection.waitForRead = async () => { readAt.push(Buffer.concat(writes).length); };
    connection.answer = async () => Buffer.from(ok("3"));
    await send(connection, name, 1);
    const whole = /** @type {typeof cases[string]} */ (cases["unstaged-any-long"]).request(8123);
    assert.deepEqual(Buffer.concat(writes), whole);
    assert.deepEqual(readAt, [37, 2048, whole.length - 2]);
    assert.deepEqual(writes.map((piece) => piece.length), [37, 2011, whole.length - 2050, 2]);
    assert.equal(writes[3]?.latin1Slice(), "\r\n");
    await assert.rejects(send(connection, name, 2, 2), /one split head at a time/);
    connection.socket.destroy();
  }
});

test("send refuses an answer that is not the case's", async () => {
  await assert.rejects(sending((n) => (n === 5 ? ok("3", "", "404 Not Found") : ok("3")), "get", 12), /get: not a 200: HTTP\/1\.1 404 Not Found/);
  await assert.rejects(sending((n) => (n === 5 ? ok("4") : ok("3")), "get", 12), /get: not the body of get: "4"/);
  await assert.rejects(sending(() => ok("3", "content-encoding: zstd\r\n"), "get", 12), /get: Content-Encoding zstd, not none/);
});

test("send refuses an answer of another length than the first", async () => {
  await assert.rejects(sending((n) => (n === 5 ? ok("3", "x-more: 1\r\n") : ok("3")), "get", 12), /an answer of another length than the first/);
});

test("an answer that never comes because the server closed is an error, not a wait", async () => {
  await assert.rejects(sending((n) => (n === 2 ? null : ok("3")), "get", 12), /the probe closed the connection|ECONNRESET/);
});

test("an answer that never comes, the connection still open, is an error once nothing has come for the connection's patience", async () => {
  const server = await standIn((n) => (n === 2 ? "" : ok("3")));
  const connection = await Connection.open(server.port);
  connection.patience = 150;
  // A client that waits without end must fail this test, not keep it waiting: after 5 seconds
  // the socket is destroyed, which ends the wait with another error than the one expected.
  const bound = setTimeout(() => connection.socket.destroy(), 5000);
  try {
    await assert.rejects(send(connection, "get", 12), /no answer from the probe in 0\.15 s/);
    assert.equal(connection.closed, false);
  } finally {
    clearTimeout(bound);
    connection.socket.destroy();
    await server.close();
  }
});
