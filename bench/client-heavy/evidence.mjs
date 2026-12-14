import assert from "node:assert/strict";
import { constants } from "node:fs";
import { lstat, open, mkdir, realpath, writeFile } from "node:fs/promises";
import { dirname, isAbsolute, join, relative, resolve, sep } from "node:path";
import { createHash } from "node:crypto";
import { execFileSync, spawnSync } from "node:child_process";
import { sourceRoots, configurationNames } from "./contract.mjs";

export const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
export const json = (value) => JSON.stringify(value, null, 2) + "\n";
export const failure = (error) => ({ name: error.name, diagnosticSha256: sha256(String(error)) });
export const clock = () => performance.now();
const inside = (base, path) => { const r = relative(base, path); return r === "" || (!isAbsolute(r) && r !== ".." && !r.startsWith(`..${sep}`)); };

async function regularBytes(absolute, limit, expectedLinks = 1n, processImage) {
  const before = await lstat(absolute, { bigint: true });
  assert.ok(before.isFile() && !before.isSymbolicLink() && before.nlink === expectedLinks, "linked-or-nonregular-source");
  assert.ok(before.size <= BigInt(limit), "evidence-file-limit");
  assert.equal(await realpath(absolute), absolute, "aliased-source-path");
  const handle = await open(absolute, constants.O_RDONLY | (constants.O_NOFOLLOW ?? 0));
  try {
    const stat = await handle.stat({ bigint: true });
    assert.ok(stat.dev === before.dev && stat.ino === before.ino && stat.size === before.size, "source-changed-during-read");
    if (processImage) {
      // Compare the descriptor we read with the pinned /proc image, not its pathname.
      const image = await processImage.stat({ bigint: true });
      assert.ok(stat.dev === image.dev && stat.ino === image.ino, "process-image-differs");
    }
    const bytes = Buffer.alloc(Number(before.size));
    let offset = 0;
    while (offset < bytes.length) {
      const result = await handle.read(bytes, offset, bytes.length - offset, offset);
      assert.ok(result.bytesRead > 0, "source-truncated-during-read"); offset += result.bytesRead;
    }
    const after = await handle.stat({ bigint: true }), leaf = await lstat(absolute, { bigint: true });
    assert.ok(after.size === before.size && after.mtimeNs === before.mtimeNs && after.ctimeNs === before.ctimeNs
      && after.nlink === expectedLinks && leaf.nlink === expectedLinks && leaf.ino === before.ino && leaf.dev === before.dev && !leaf.isSymbolicLink()
      && await realpath(absolute) === absolute, "source-changed-during-read");
    return bytes;
  } finally { await handle.close(); }
}

// These receipts describe observations by this process, not an independent approval.
export function command(command, args, cwd) {
  const startedAt = clock();
  if (process.platform === "win32" && /\.cmd$/i.test(command)) {
    assert.ok(![command, ...args].some((arg) => /[&|<>^%!"\r\n]/.test(arg)), "unsafe-batch-argument");
  }
  const batch = process.platform === "win32" && /\.cmd$/i.test(command);
  const result = spawnSync(batch ? "cmd.exe" : command, batch ? ["/d", "/c", command, ...args] : args,
    { cwd, windowsHide: true, maxBuffer: 64 * 1024 ** 2 });
  const stdout = result.stdout ?? Buffer.alloc(0), stderr = result.stderr ?? Buffer.alloc(0);
  return { stdout, stderr, receipt: { command, args, configurationNames: configurationNames(process.env), startedAt, endedAt: clock(), status: result.status, signal: result.signal,
    failure: result.error ? failure(result.error) : null, stdout: { bytes: stdout.length, sha256: sha256(stdout) },
    stderr: { bytes: stderr.length, sha256: sha256(stderr) } } };
}

export async function closeObserved(resource, close, observed) {
  const receipt = { resource, startedAt: clock(), endedAt: null, returned: false, observed: null, failure: null };
  try { await close(); receipt.returned = true; receipt.observed = await observed(); }
  catch (error) { receipt.failure = failure(error); }
  receipt.endedAt = clock();
  return receipt;
}

export class Evidence {
  constructor(root, out) {
    this.root = resolve(root); this.out = resolve(out);
    this.limits = { fileBytes: 128 * 1024 ** 2 };
  }
  async save(path, value) {
    assert.ok(!isAbsolute(path) && inside(this.out, resolve(this.out, path)), "unsafe-evidence-output");
    await mkdir(dirname(join(this.out, path)), { recursive: true });
    await writeFile(join(this.out, path), json(value));
  }
  async file(base, path, fileBytes = this.limits.fileBytes, processImage) {
    const absolute = resolve(base, path);
    assert.ok(inside(base, absolute), "source-path-escape");
    // Check every ancestor, not just the leaf: package roots can be junctions.
    let ancestor = resolve(base);
    for (const part of ["", ...relative(base, absolute).split(sep).slice(0, -1)]) {
      ancestor = join(ancestor, part);
      const stat = await lstat(ancestor);
      assert.ok(stat.isDirectory() && !stat.isSymbolicLink(), "linked-source-ancestor");
    }
    const bytes = await regularBytes(absolute, fileBytes, 1n, processImage);
    return { bytes: bytes.length, sha256: sha256(bytes) };
  }
  git(args) {
    return execFileSync("git", args, { cwd: this.root, maxBuffer: 64 * 1024 ** 2, windowsHide: true,
      env: { ...process.env, GIT_NO_LAZY_FETCH: "1", GIT_NO_REPLACE_OBJECTS: "1", GIT_TERMINAL_PROMPT: "0", GIT_OPTIONAL_LOCKS: "0" } });
  }
  source() {
    assert.ok(!Object.keys(process.env).some((key) => /^GIT_(DIR|WORK_TREE|COMMON_DIR|INDEX_FILE)$/i.test(key)), "redirected Git checkout");
    const commit = this.git(["rev-parse", "HEAD"]).toString().trim();
    assert.match(commit, /^[a-f0-9]{40}$/);
    assert.equal(this.git(["status", "--porcelain", "--untracked-files=all", "--", ...sourceRoots]).length, 0, "dirty benchmark source");
    const tracked = this.git(["ls-files", "-v", "-z", "--", ...sourceRoots]).toString().split("\0");
    assert.ok(tracked.every((entry) => !entry || entry.startsWith("H ")), "hidden or unmerged benchmark source");
    return commit;
  }
  async tool(commandName, args, label) {
    const result = command(commandName, args, this.root);
    await this.save(`evidence/${label}.json`, result.receipt);
    return result;
  }
}
