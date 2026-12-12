// Report-only Linux diagnostic. No gated reader imports it or consumes its output.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, statSync } from "node:fs";
import { constants, tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { WARM, COUNTED } from "./figures.mjs";
import { connect, send, start } from "./probe.mjs";
import { cases, selectConnection } from "./requests.mjs";

/** Two cumulative response-byte cuts, taken on the same verified kept socket.
 * @param {string} trace @param {number} pid @param {number} warm @param {number} end */
export function syscallWindow(trace, pid, warm, end) {
  const refuse = () => { throw new Error("incomplete or inconsistent native syscall trace"); };
  if (!(warm > 0 && end > warm && trace.endsWith("\n"))) refuse();
  /** @type {Map<string, string>} */
  const pending = new Map();
  // A child can run and even exit before the parent's clone resumes. Reconcile
  // both sides at EOF rather than reopening an already exited child.
  const declared = new Set([String(pid)]);
  const observed = new Set();
  const exited = new Set();
  const privateFiles = new Set();
  /** @type {Map<string, number>} */
  const counts = new Map();
  /** @type {Map<string, number> | undefined} */
  let baseline;
  let fd, bytes = 0, closed = false;
  let finished = false;
  for (const line of trace.trimEnd().split("\n")) {
    const row = /^(\d+)\s+(.+)$/.exec(line);
    if (!row) return refuse();
    const [, tid, record] = row;
    if (exited.has(tid)) refuse();
    observed.add(tid);
    if (record === "+++ exited with 0 +++") {
      if (pending.has(tid)) refuse();
      exited.add(tid);
      continue;
    }
    let call = record;
    if (record.endsWith("<unfinished ...>")) {
      if (pending.has(tid)) refuse();
      pending.set(tid, record.slice(0, -"<unfinished ...>".length).trimEnd());
      continue;
    }
    const resumed = /^<\.\.\. (\w+) resumed>(.*)$/.exec(record);
    if (resumed) {
      const prefix = pending.get(tid);
      if (!prefix?.startsWith(resumed[1] + "(")) return refuse();
      pending.delete(tid);
      call = prefix + resumed[2];
    } else if (pending.has(tid)) refuse();
    // -e raw=all: no application strings or decoded structs. Only completed
    // records count; an unfinished entry and its return are one call.
    const match = /^([a-z][a-z0-9_]*)\(((?:(?:0x[\da-f]+|0)(?:, (?:0x[\da-f]+|0))*)?)\)\s+= (0x[\da-f]+|0|-1 [A-Z][A-Z0-9_]+ \([^()]*\)|\?)$/.exec(call);
    if (!match || match[1].startsWith("syscall_0x")) return refuse();
    const [, name, args, result] = match;
    if (fd !== undefined && !finished) {
      if (result === "?") refuse();
      counts.set(name, (counts.get(name) ?? 0) + 1);
    }
    const value = Number(result);
    if (["clone", "clone3", "fork", "vfork"].includes(name) && value > 0) {
      const child = String(value);
      // One declaration per lifetime: a reused or root ID could otherwise let one
      // exit stand for two lifetimes and hide a child that left no records.
      if (declared.has(child)) refuse();
      declared.add(child);
      // A fork completed before accept cannot have inherited the socket.
      // Raw clone3 arguments, in particular, do not prove CLONE_FILES.
      if (Number(tid) === pid && fd === undefined && (name === "fork" || name === "vfork")) privateFiles.add(child);
    }
    if (/^accept4?$/.test(name) && value >= 0) {
      if (fd !== undefined || Number(tid) !== pid) refuse();
      fd = value;
    }
    if (fd === undefined || closed || !args || privateFiles.has(tid)) continue;
    if (value >= 0 && ["close_range", "dup2", "dup3"].includes(name)) refuse();
    // The kernel uses the low 32 bits of an fd argument.
    if (Number(BigInt.asUintN(32, BigInt(args.split(",", 1)[0]))) !== fd) continue;
    // Only the accepting thread supplies cuts. Refuse ambiguous sharing or
    // inheritance rather than letting another table's fd stand for the socket.
    if (name === "close" && value === 0) {
      if (Number(tid) !== pid) refuse();
      closed = true;
    }
    if (!["sendto", "sendmsg", "write", "writev"].includes(name) || !(value > 0)) continue;
    if (Number(tid) !== pid) refuse();
    bytes += value;
    if ((!baseline && bytes > warm) || bytes > end) refuse();
    if (bytes === warm) baseline = new Map(counts);
    finished ||= bytes === end;
  }
  if (!closed || pending.size || !finished || !baseline) return refuse();
  for (const tid of observed) if (!declared.has(tid)) refuse();
  for (const tid of declared) if (!exited.has(tid)) refuse();
  for (const [name, count] of baseline) counts.set(name, counts.get(name) - count);
  return counts;
}

/** @param {string} binary @param {string} name @param {string} cpu @param {number} port
 * @param {Map<string, Buffer>} answers @param {AbortSignal} interrupt */
async function measure(binary, name, cpu, port, answers, interrupt) {
  const scratch = mkdtempSync(join(tmpdir(), "request-cost-syscalls-"));
  const syscallLog = join(scratch, "trace");
  try {
    const { configuration, own } = cases[name];
    const deadline = AbortSignal.any([AbortSignal.timeout(30_000), interrupt]);
    const probe = await start(binary, configuration, { cpu, port, own, syscallLog, deadline });
    let warm, end, answer;
    try {
      const connection = await connect(name, port, undefined, deadline);
      try {
        const first = await send(connection, name, WARM);
        warm = connection.socket.bytesRead;
        answer = await send(connection, name, COUNTED);
        assert.ok(first.equals(answer));
        end = connection.socket.bytesRead;
        await connection.finishAnswers();
      } finally {
        connection.socket.destroy();
      }
    } finally {
      await probe.stop();
    }
    deadline.throwIfAborted();
    assert.ok(statSync(syscallLog).size <= 16 * 1024 * 1024);
    const pid = Number(readFileSync(syscallLog + ".pid", "utf8"));
    const counts = syscallWindow(readFileSync(syscallLog, "utf8"), pid, warm, end);
    if (answers.has(name)) assert.ok(answer.equals(answers.get(name)), "different masked answers");
    answers.set(name, answer);
    return counts;
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

/** @param {string} label @param {string} name @param {() => Promise<Map<string, number>>} observe */
export async function reportCase(label, name, observe) {
  try {
    const counts = await observe();
    const total = [...counts.values()].reduce((a, b) => a + b, 0);
    return [...[...counts].sort(), ["**Total**", total]].map(([call, n]) =>
      `| ${label} | \`${name}\` | ${call} | ${n} | ${Number(n) / COUNTED} |`).join("\n");
  } catch {
    return `| ${label} | \`${name}\` | unavailable (probe, wire or trace not verified) | unavailable | unavailable |`;
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [base, head, cpu, port = "8080"] = process.argv.slice(2);
  assert.ok(process.platform === "linux" && base && head && /^\d+$/.test(cpu), "usage: node syscalls.mjs BASE_PROBE HEAD_PROBE CPU [PORT]");
  const modes = [base, head].map(bin => readFileSync(bin + ".own-http1", "utf8"));
  assert.ok(modes.every(mode => ["with\n", "native\n", "without\n"].includes(mode)));
  assert.ok(!(modes.includes("native\n") && modes.includes("without\n")));
  selectConnection(modes.includes("native\n"));
  const hash = (/** @type {string} */ path) => createHash("sha256").update(readFileSync(path)).digest("hex");
  const single = hash(base) === hash(head);
  assert.ok(!single || modes[0] === modes[1]);
  console.log("### Native syscall totals (report only)\n\n| Build | Case | Syscall | Calls in 1,000 requests | Calls/request |\n| --- | --- | --- | ---: | ---: |");
  const answers = new Map();
  const interrupt = new AbortController();
  const signals = /** @type {const} */ (["SIGHUP", "SIGINT", "SIGTERM"]);
  const abort = (/** @type {typeof signals[number]} */ signal) => {
    interrupt.abort();
    process.exitCode = 128 + constants.signals[signal];
  };
  for (const signal of signals) process.on(signal, abort);
  try {
    for (const [label, binary] of single ? [["observed", head]] : [["base", base], ["head", head]]) {
      for (const name of ["get", "post", "get-10-own"]) {
        if (interrupt.signal.aborted) break;
        console.log(await reportCase(label, name, () => measure(binary, name, cpu, Number(port), answers, interrupt.signal)));
      }
    }
  } finally {
    for (const signal of signals) process.off(signal, abort);
  }
}
