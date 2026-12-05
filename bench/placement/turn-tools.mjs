// One perf/wrk turn. EOF on the shell's private input (including shell death) or a signal
// stops both tools. Only the still-owned direct children are signalled, through their handles.
import { spawn } from "node:child_process";
import { closeSync, constants, fstatSync, openSync, writeSync } from "node:fs";

const [seconds, pid, events, perfOutput, wrkOutput, loadCpus, ...wrkArgs] = process.argv.slice(2);
const deadline = (Number(seconds) + 5) * 1000;
const grace = 2000;
process.stderr.on("error", () => {});
if (!/^[1-9][0-9]*$/.test(seconds ?? "") || deadline > 2 ** 31 - 1 || !wrkArgs.length) {
  console.error("turn tools: invalid turn duration or missing wrk arguments");
  process.exit(1);
}

const active = new Map();
let output, startWrk, signalWork, escalation, reapLimit, stopping = false, startedWrk = false;
let log, writes = 0, flushLimit;
function report(reason) {
  const line = `turn tools: ${reason}\n`;
  // Failure diagnostics stay beside the turn even when the caller is not reading stderr.
  // Do not reuse a pre-existing path or open a FIFO.
  try {
    log ??= openSync(`${perfOutput}.tools.log`, constants.O_WRONLY | constants.O_CREAT | constants.O_EXCL, 0o600);
    writeSync(log, line);
  } catch { /* stderr is still best effort if the record cannot be written */ }
  writes++;
  process.stderr.write(line, () => { if (--writes === 0) clearTimeout(flushLimit); });
}
function closeOutput() {
  if (output !== undefined) closeSync(output);
  output = undefined;
}
function finish() {
  if (active.size || (!stopping && !startedWrk)) return;
  clearImmediate(signalWork);
  clearTimeout(escalation);
  clearTimeout(reapLimit);
  process.stdin.destroy();
  if (writes && flushLimit === undefined) flushLimit = setTimeout(() => process.exit(1), 250);
}
function stop(reason) {
  if (stopping) return;
  stopping = true;
  process.exitCode = 1;
  report(reason);
  clearTimeout(startWrk);
  closeOutput();
  for (const { timer } of active.values()) clearTimeout(timer);
  // libuv can reap several children before delivering the first exit event. Signal
  // only after that callback batch, when every reaped handle has left the map.
  if (active.size) signalWork = setImmediate(() => {
    for (const { child } of active.values()) child.kill("SIGTERM");
    escalation = setTimeout(() => { signalWork = setImmediate(() => {
      for (const { child } of active.values()) child.kill("SIGKILL");
      reapLimit = setTimeout(() => {
        report(`cleanup unconfirmed for ${[...active.keys()].join(" and ")}`);
        process.exit(1);
      }, grace);
    }); }, grace);
  });
  finish();
}
function start(name, command, args, output = "inherit") {
  const expires = performance.now() + deadline;
  const child = spawn(command, args, { stdio: ["ignore", output, "inherit"] });
  const overdue = `${name} did not finish within ${deadline / 1000} s`;
  const running = { child, expires, overdue, timer: undefined };
  const checkDeadline = () => {
    const remaining = expires - performance.now();
    if (remaining <= 0) stop(overdue);
    else running.timer = setTimeout(checkDeadline, Math.ceil(remaining));
  };
  active.set(name, running);
  checkDeadline();
  const ended = (failure) => {
    clearTimeout(running.timer);
    active.delete(name);
    if (failure) stop(failure);
    finish();
  };
  let spawned = false;
  child.once("spawn", () => { spawned = true; });
  child.on("error", () => {
    if (!spawned) ended(`${name} could not be started`);
    else stop(`${name} could not be signalled`);
  });
  child.once("exit", (code, signal) => ended(performance.now() >= expires ? overdue :
    code === 0 ? null : `${name} ended with ${signal ?? `status ${code}`}`));
}

for (const signal of ["SIGHUP", "SIGINT", "SIGTERM"]) process.on(signal, () => stop(`cancelled by ${signal}`));
for (const event of ["end", "close", "error"]) process.stdin.once(event, () => {
  if (active.size || !startedWrk) stop("cancelled because the turn shell's input closed");
});
process.stdin.resume();

// Open the existing empty output files before the counted window; do not wait on a FIFO.
try {
  output = openSync(wrkOutput, constants.O_WRONLY | constants.O_NONBLOCK | constants.O_NOFOLLOW);
  if (!fstatSync(output).isFile()) throw new Error("not a regular file");
} catch {
  stop("could not open wrk output");
}
if (!stopping) {
  start("perf", "perf", ["stat", "-x,", "-e", events, "-p", pid, "-o", perfOutput, "--", "sleep", `${seconds}.4`]);
  startWrk = setTimeout(() => {
    if (stopping) return;
    const perf = active.get("perf");
    if (perf && performance.now() >= perf.expires) return stop(perf.overdue);
    startedWrk = true;
    start("wrk", "taskset", ["-c", loadCpus, "wrk", ...wrkArgs], output);
    closeOutput();
  }, 100);
}
