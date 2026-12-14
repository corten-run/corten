// Opt-in real Linux apparatus controls. No framework qualification or Rust build.
import assert from "node:assert/strict";
import test from "node:test";
import { mkdtemp, mkdir, readFile, writeFile, rm, realpath, lstat, copyFile, rename } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, relative, isAbsolute } from "node:path";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { createReadStream } from "node:fs";
import { createHash } from "node:crypto";
import { Evidence } from "./evidence.mjs";
import { launchBrowser, browserIdentity, captureExecutable, nodeIdentity } from "./launch.mjs";

const enabled = process.platform === "linux" && process.env.CLIENT_LINUX_CONTROLS === "1";
async function fileHash(path) {
  const hash = createHash("sha256"); for await (const chunk of createReadStream(path)) hash.update(chunk); return hash.digest("hex");
}
async function fixture(t) {
  const root = await mkdtemp(join(tmpdir(), "client-linux-control-")), out = join(root, "saved"); await mkdir(out);
  t.after(async () => { const r = relative(tmpdir(), root); assert.ok(r && !isAbsolute(r) && !r.startsWith("..")); await rm(root, { recursive: true, force: true }); });
  return { root, out, e: new Evidence(root, out) };
}

test("Linux Node identity hashes the actual process image", { skip: !enabled, timeout: 60000 }, async (t) => {
  const f = await fixture(t), image = await realpath("/proc/self/exe"), identity = await nodeIdentity(f.e);
  await f.e.save("evidence/node.json", identity);
  assert.equal(identity.version, process.version);
  assert.equal(identity.executablePath, image);
  assert.equal(identity.executable.bytes, (await lstat(image)).size);
  assert.equal(identity.executable.sha256, await fileHash(image));
  t.diagnostic(JSON.stringify({ version: identity.version, bytes: identity.executable.bytes, sha256: identity.executable.sha256 }));
});

test("Linux process-image capture rejects a same-path replacement after the pathname check", { skip: !enabled, timeout: 10000 }, async (t) => {
  const f = await fixture(t), path = join(f.root, "live-image"), original = join(f.root, "original-image");
  const replacement = join(f.root, "replacement-image");
  assert.ok((await lstat(await realpath("/bin/sleep"))).size <= 1024 ** 2);
  await copyFile("/bin/sleep", path);
  const different = await readFile(path);
  different[different.length - 1] ^= 1;
  await writeFile(replacement, different); // Same size, different inode and bytes; never executed.
  const child = spawn(path, ["30"], { stdio: "ignore" });
  await once(child, "spawn");
  const closed = once(child, "close");
  try {
    const proc = `/proc/${child.pid}/exe`;
    const identity = await captureExecutable(f.e, "node", path, proc);
    assert.equal(identity.executable.sha256, await fileHash(proc));

    // Insert a deterministic race between the producer's pathname check and
    // its actual read. The live process still holds the moved original inode.
    const read = f.e.file.bind(f.e);
    f.e.file = async (...args) => {
      await rename(path, original);
      await rename(replacement, path);
      return read(...args);
    };
    await assert.rejects(captureExecutable(f.e, "node", path, proc), /process-image-differs/);
    assert.equal(await realpath(proc), original);

    await rename(original, path);
    f.e.file = read;
    assert.deepEqual(await captureExecutable(f.e, "node", path, proc), identity);
  } finally { child.kill("SIGKILL"); await closed; }
});

test("Linux headless launch hashes the owned process image, not full Chromium", { skip: !enabled, timeout: 120000 }, async (t) => {
  const { chromium } = await import("playwright"), f = await fixture(t);
  const launched = await launchBrowser(chromium), child = launched.process;
  const stages = [{ stage: "launched", at: performance.now() }];
  try {
    const identity = await browserIdentity(f.e, launched), actual = await realpath(`/proc/${child.pid}/exe`);
    await f.e.save("evidence/browser.json", identity);
    stages.push({ stage: "image-saved", at: performance.now() });
    assert.equal(identity.executablePath, actual); assert.equal(identity.executable.sha256, await fileHash(actual));
    assert.notEqual(identity.executablePath, await realpath(chromium.executablePath()));
    assert.notEqual(identity.executable.sha256, await fileHash(chromium.executablePath()));
    stages.push({ stage: "image-compared", at: performance.now() });
    const context = await launched.browser.newContext(), page = await context.newPage(); await page.setContent("<h1>native control</h1>");
    assert.equal(await page.locator("h1").textContent(), "native control"); await context.close();
    stages.push({ stage: "context-closed", at: performance.now() });
    t.diagnostic(JSON.stringify({ pid: child.pid, actual, defaultExecutable: chromium.executablePath(), executableSha256: identity.executable.sha256 }));
  } finally { await launched.close(); }
  assert.equal(launched.browser.isConnected(), false); assert.ok(child.exitCode !== null || child.signalCode !== null);
  stages.push({ stage: "process-closed", at: performance.now() });
  t.diagnostic(JSON.stringify({ stages }));
});
