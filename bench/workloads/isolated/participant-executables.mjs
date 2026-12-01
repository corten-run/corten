import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { closeSync, fstatSync, openSync, readFileSync, readSync, statSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { limits } from "./process.mjs";

const hash = (value) => createHash("sha256").update(value).digest("hex");
const serial = (value) => JSON.stringify(value);
const helper = fileURLToPath(import.meta.url);
const keys = ["dev", "ino", "size", "mtimeNs", "ctimeNs"];
const inode = ({ dev, ino }) => `${dev}:${ino}`;
const helperOutputLimit = 16 * 2 ** 20;
const helperEnv = { PATH: "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin", HOME: "/root", LANG: "C.UTF-8" };
const hashOperations = ["executable-hash-before", "executable-hash-read", "executable-hash-after"];
const proofOperations = [...hashOperations, "executable-hash-helper", "executable-hash-result", "executable-hash-recheck", "executable-proof-publish"];
const proofCodes = ["identity-ctime", "ENOENT", "EACCES", "EPERM", "EIO", "ENOSPC", "EDQUOT", "EMFILE", "ENFILE", "EBADF",
  "ETIMEDOUT", "ENOBUFS", "ERR_ASSERTION", "unknown"];

export function executableProofFailure(operation, error, ref) {
  assert.ok(proofOperations.includes(operation));
  const code = proofCodes.includes(error?.code) ? error.code : "unknown";
  return Object.assign(new Error(`${operation}: ${code}`), { operation, code, ...(ref ? { executableRef: ref } : {}) });
}

export function executableProofFailureMessage(failure) {
  if (!proofOperations.includes(failure?.operation) || !proofCodes.includes(failure.code)) return "host-executable-proof-incomplete";
  const ref = /^[a-f0-9]{64}$/.test(failure.executableRef) ? ` (${failure.executableRef})` : "";
  return `host-executable-proof-incomplete: ${failure.operation}: ${failure.code}${ref}`;
}

function fileIdentity(info) {
  assert.ok(info.isFile());
  return Object.fromEntries(keys.map((key) => [key, String(info[key])]));
}
export function executableIdentity(fd) { return fileIdentity(fstatSync(fd, { bigint: true })); }

export function executableReference(identity) {
  assert.deepEqual(Object.keys(identity), keys);
  for (const value of Object.values(identity)) assert.match(value, /^\d+$/);
  return hash(serial(identity));
}
function checkIdentity(fd, identity, info = fstatSync(fd, { bigint: true })) {
  const actual = fileIdentity(info);
  if (actual.ctimeNs !== identity.ctimeNs && keys.every((key) => key === "ctimeNs" || actual[key] === identity[key]))
    throw Object.assign(new Error("executable change time differs"), { code: "identity-ctime" });
  assert.deepEqual(actual, identity, "sampled executable inode changed");
}

export function hashExecutableDescriptor(fd, identity, checkDeadline) {
  checkDeadline?.();
  const ref = executableReference(identity);
  const stage = (operation, work) => {
    try { return work(); } catch (error) { throw executableProofFailure(operation, error, ref); }
  };
  stage("executable-hash-before", () => checkIdentity(fd, identity));
  const digest = createHash("sha256"), buffer = Buffer.alloc(1024 * 1024);
  stage("executable-hash-read", () => {
    for (let offset = 0;;) {
      checkDeadline?.();
      const n = readSync(fd, buffer, 0, buffer.length, offset);
      checkDeadline?.();
      if (n === 0) { assert.equal(String(offset), identity.size); break; }
      digest.update(buffer.subarray(0, n)); offset += n;
    }
  });
  stage("executable-hash-after", () => checkIdentity(fd, identity));
  return digest.digest("hex");
}

function sealExecutables(values, descriptors) {
  try {
    return execFileSync(process.execPath, [helper, "--hash-open-executables"], {
      input: serial(values), encoding: "utf8", timeout: limits.readyMs, maxBuffer: helperOutputLimit,
      stdio: ["pipe", "pipe", "ignore", ...descriptors], windowsHide: true,
      env: helperEnv,
    });
  } catch (error) {
    throw helperFailure(values, error);
  }
}

function helperFailure(values, error) {
  let reported;
  if (error.status === 2 && !error.signal && typeof error.stdout === "string" && error.stdout.length <= 256) {
    try { reported = JSON.parse(error.stdout); } catch { /* Not a fixed helper failure. */ }
  }
  if (hashOperations.includes(reported?.operation) && proofCodes.includes(reported.code) && values.some(({ ref }) => ref === reported.executableRef))
    return executableProofFailure(reported.operation, reported, reported.executableRef);
  return executableProofFailure("executable-hash-helper", error);
}

function checkSeal(bytes, values, descriptors) {
  let result;
  try {
    result = JSON.parse(bytes); assert.ok(Array.isArray(result)); assert.equal(result.length, values.length);
    result.forEach((entry, i) => {
      assert.deepEqual(Object.keys(entry).sort(), ["identity", "ref", "sha256"]);
      assert.deepEqual({ ref: entry.ref, identity: entry.identity }, values[i]);
      assert.match(entry.sha256, /^[a-f0-9]{64}$/);
    });
  } catch (error) { throw executableProofFailure("executable-hash-result", error); }
  result.forEach(({ ref, identity }, i) => {
    try { checkIdentity(descriptors[i], identity); }
    catch (error) { throw executableProofFailure("executable-hash-recheck", error, ref); }
  });
  return result;
}

export class ExecutableHelperUnsettled extends Error {
  constructor() { super("Browser executable hash helper did not close"); }
}

// Browser uses the same inherited-descriptor protocol at checkpoint and finish.
// The supervisor bounds checkpoint settlement; finish must bound its own.
function sealAsync(values, descriptors, signal, timeout) {
  signal?.throwIfAborted();
  const deadline = timeout === undefined ? Infinity : performance.now() + timeout;
  return new Promise((resolve, reject) => {
    const child = spawn(process.execPath, [helper, "--hash-open-executables"], {
      stdio: ["pipe", "pipe", "ignore", ...descriptors], windowsHide: true, env: helperEnv,
    });
    const { stdin, stdout } = child;
    const chunks = []; let length = 0, problem, stopping = false, timer, joinTimer, joinCutoff;
    function stop(error) {
      problem ??= error;
      if (stopping) return;
      stopping = true;
      clearTimeout(timer);
      signal?.removeEventListener("abort", abort);
      if (timeout !== undefined) {
        joinCutoff = performance.now() + limits.killMs;
        joinTimer = setTimeout(() => reject(new ExecutableHelperUnsettled()), limits.killMs);
      }
      // unref does not cancel an outstanding write request.
      stdin?.destroy();
      stdout?.destroy();
      if (child.pid) {
        try { child.kill("SIGKILL"); } catch { /* Only close establishes settlement. */ }
      }
    }
    const abort = () => stop(signal.reason);
    // An asynchronous spawn failure can report no stdio handles.
    child.on("error", (error) => { problem ??= error; });
    child.once("close", (status, signalName) => {
      clearTimeout(timer); clearTimeout(joinTimer);
      signal?.removeEventListener("abort", abort);
      if (joinCutoff !== undefined && performance.now() >= joinCutoff) return reject(new ExecutableHelperUnsettled());
      if (timeout !== undefined && performance.now() >= deadline) problem ??= { code: "ETIMEDOUT" };
      const output = Buffer.concat(chunks).toString("utf8");
      if (problem || !stdin || !stdout || status !== 0 || signalName)
        reject(helperFailure(values, problem ?? { status, signal: signalName, stdout: output }));
      else resolve(output);
    });
    stdout?.on("data", (bytes) => {
      if (problem) return;
      length += bytes.length;
      if (length > helperOutputLimit) stop({ code: "ENOBUFS" }); else chunks.push(bytes);
    });
    stdout?.on("error", stop);
    stdin?.on("error", stop);
    // Neither the helper nor its pipes may keep the caller alive past its bound.
    child.unref(); stdin?.unref(); stdout?.unref();
    if (timeout !== undefined) timer = setTimeout(() => stop({ code: "ETIMEDOUT" }), Math.max(0, Math.ceil(deadline - performance.now())));
    signal?.addEventListener("abort", abort, { once: true });
    if (signal?.aborted) abort();
    else if (stdin && stdout) stdin.end(serial(values));
  });
}

/** Pin the actual sampled inode, not a pathname that could be replaced after exit. */
export function participantExecutables() {
  const entries = new Map(), transactions = [], retired = new Map(); let closed = false;
  function closeEntries() { for (const { fd } of entries.values()) closeSync(fd); entries.clear(); }
  function beginFinish() {
    assert.equal(closed, false); assert.equal(transactions.length, 0); closed = true;
  }
  function finishInput() {
    const captured = [...entries];
    const values = captured.map(([ref, { fd, identity }]) => {
      if (!retired.has(inode(identity))) return { ref, identity };
      const info = fstatSync(fd, { bigint: true }), actual = fileIdentity(info);
      if (actual.ctimeNs === identity.ctimeNs || info.nlink !== 0n ||
        !keys.every((key) => key === "ctimeNs" || actual[key] === identity[key])) return { ref, identity };
      // The measured identity closed before cleanup. For a later unlink,
      // recheck the same pinned descriptor under its stable current identity.
      return { ref: executableReference(actual), identity: actual };
    });
    return { captured, values, fds: captured.map(([, { fd }]) => fd) };
  }
  function finishProof({ captured, values, fds }, bytes) {
    const sealed = checkSeal(bytes, values, fds);
    const result = sealed.map(({ sha256 }, i) => {
      const [ref, { identity }] = captured[i], early = retired.get(inode(identity));
      if (early && sha256 !== early.sha256) throw executableProofFailure("executable-hash-recheck", { code: "ERR_ASSERTION" }, ref);
      return { ref, identity, sha256 };
    });
    return { schema: "benchmark-participant-executables/v1", executables: result };
  }
  function sampledRef({ captured, values }, error) {
    const i = values.findIndex(({ ref }) => ref === error?.executableRef);
    return i >= 0 && captured[i][0] !== error.executableRef
      ? executableProofFailure(error.operation, error, captured[i][0]) : error;
  }
  return Object.freeze({
    transaction(action) {
      assert.equal(closed, false);
      const added = []; transactions.push(added); let committed = false;
      try {
        const value = action();
        assert.ok(!value || typeof value.then !== "function", "executable capture transactions must be synchronous");
        committed = true; return value;
      } finally {
        assert.equal(transactions.pop(), added);
        if (committed) {
          // A successful inner census still belongs to its enclosing observation.
          if (transactions.length) for (const ref of added) transactions.at(-1).push(ref);
        } else {
          for (const ref of added) { closeSync(entries.get(ref).fd); entries.delete(ref); }
        }
      }
    },
    capture(pid) {
      assert.equal(closed, false); assert.equal(process.platform, "linux");
      assert.ok(Number.isSafeInteger(pid) && pid > 0);
      const path = `/proc/${pid}/exe`, fd = openSync(path, "r");
      let retained = false;
      try {
        const identity = executableIdentity(fd), info = statSync(path, { bigint: true });
        assert.deepEqual(Object.fromEntries(keys.map((key) => [key, String(info[key])])), identity);
        if (retired.size) assert.ok(!retired.has(inode(identity)), "retired executable inode recurred");
        const ref = executableReference(identity);
        if (!entries.has(ref)) {
          entries.set(ref, { fd, identity }); retained = true;
          transactions.at(-1)?.push(ref);
        }
        return { executableRef: ref, executableIdentity: identity };
      } finally { if (!retained) closeSync(fd); }
    },
    recheck(pid, evidence, observing) {
      assert.equal(closed, false);
      const expected = evidence.executableIdentity;
      observing("executable-recheck-reference", () => assert.equal(evidence.executableRef, executableReference(expected)));
      const info = statSync(`/proc/${pid}/exe`, { bigint: true });
      const actual = Object.fromEntries(keys.map((key) => [key, String(info[key])]));
      const operation = actual.dev !== expected.dev || actual.ino !== expected.ino ? "executable-recheck-inode"
        : actual.size !== expected.size || actual.mtimeNs !== expected.mtimeNs ? "executable-recheck-size-or-mtime"
        : "executable-recheck-ctime";
      observing(operation, () => assert.deepEqual(actual, expected));
    },
    checkPinned(evidence) {
      const entry = entries.get(evidence.executableRef);
      assert.ok(entry);
      assert.deepEqual(executableIdentity(entry.fd), evidence.executableIdentity);
    },
    async retire(refs, signal, recheck) {
      assert.ok(!closed && !transactions.length && !retired.size);
      if (!refs.length) return;
      const owned = new Set(refs);
      assert.equal(owned.size, refs.length);
      const selected = refs.map((ref) => entries.get(ref));
      const inodes = new Set(selected.map(({ identity }) => inode(identity)));
      const checkAliases = () => {
        for (const [ref, { identity }] of entries)
          assert.ok(!inodes.has(inode(identity)) || owned.has(ref), "retiring executable has a different sampled identity");
      };
      checkAliases();
      const values = refs.map((ref, i) => ({ ref, identity: selected[i].identity }));
      const fds = selected.map(({ fd }) => fd);
      const links = fds.map((fd) => fstatSync(fd, { bigint: true }).nlink);
      assert.ok(links.every((count) => count > 0n), "retiring executable already unlinked");
      const bytes = await sealAsync(values, fds, signal);
      signal.throwIfAborted(); assert.ok(!closed && !transactions.length);
      recheck(); checkAliases();
      const result = checkSeal(bytes, values, fds);
      fds.forEach((fd, i) => {
        const info = fstatSync(fd, { bigint: true });
        assert.ok(info.nlink === links[i], "retiring executable link count changed");
        checkIdentity(fd, values[i].identity, info);
      });
      result.forEach((entry) => retired.set(inode(entry.identity), entry));
    },
    finish() {
      beginFinish();
      try {
        const input = finishInput(), { values, fds } = input;
        try { return finishProof(input, values.length ? sealExecutables(values, fds) : "[]"); }
        catch (error) { throw sampledRef(input, error); }
      } finally { closeEntries(); }
    },
    async finishBrowser(signal) {
      beginFinish();
      try {
        signal?.throwIfAborted();
        const input = finishInput(), { values, fds } = input;
        try {
          const bytes = values.length ? await sealAsync(values, fds, signal, limits.browserSealMs) : "[]";
          signal?.throwIfAborted();
          return finishProof(input, bytes);
        } catch (error) { throw sampledRef(input, error); }
      } finally { closeEntries(); }
    },
    close() {
      assert.equal(transactions.length, 0);
      if (!closed) { closed = true; closeEntries(); }
    },
  });
}

if (process.argv[1] === helper) {
  try {
    assert.deepEqual(process.argv.slice(2), ["--hash-open-executables"]);
    const values = JSON.parse(readFileSync(0, "utf8")); assert.ok(Array.isArray(values));
    const result = values.map(({ ref, identity }, i) => {
      assert.equal(ref, executableReference(identity));
      return { ref, identity, sha256: hashExecutableDescriptor(i + 3, identity) };
    });
    process.stdout.write(serial(result));
  } catch (error) {
    if (hashOperations.includes(error?.operation)) {
      const { operation, code, executableRef } = error;
      process.stdout.write(serial({ operation, code, executableRef }));
    }
    process.exitCode = 2; // No paths, descriptor contents or raw diagnostics.
  }
}
