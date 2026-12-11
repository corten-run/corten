import assert from "node:assert/strict";
import { constants, closeSync, fstatSync, fsyncSync, lstatSync, openSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";

export function physical(path, directory = true) {
  path = resolve(path);
  let current = path;
  while (true) {
    const stat = lstatSync(current);
    assert.ok(!stat.isSymbolicLink(), "symlink/junction boundary refused");
    if (current === path) assert.ok(directory ? stat.isDirectory() : stat.isFile(), "wrong physical file type");
    if (dirname(current) === current) break;
    current = dirname(current);
  }
  assert.equal(realpathSync(path), path, "physical boundary changed");
  return path;
}

const same = (a, b) => ["dev", "ino", "size", "mtimeMs", "ctimeMs", "nlink"].every((k) => a[k] === b[k]);

export function readRegular(path) { return readEvidenceFile(path, false); }

function readEvidenceFile(path, sync) {
  physical(dirname(path));
  const before = lstatSync(path);
  assert.ok(before.isFile() && !before.isSymbolicLink() && before.nlink === 1, "link/special evidence file refused");
  // Windows requires write access for FlushFileBuffers even though we only read.
  const access = sync && process.platform === "win32" ? constants.O_RDWR : constants.O_RDONLY;
  const fd = openSync(path, access | (constants.O_NOFOLLOW ?? 0));
  try {
    assert.ok(same(before, fstatSync(fd)), "file replaced before read");
    const bytes = readFileSync(fd);
    if (sync) fsyncSync(fd);
    assert.ok(same(before, fstatSync(fd)) && same(before, lstatSync(path)), "file mutated while reading");
    physical(dirname(path));
    return bytes;
  } finally { closeSync(fd); }
}

export function durable(path, bytes) {
  physical(dirname(path));
  const fd = openSync(path, "wx", 0o600);
  try { writeFileSync(fd, bytes); fsyncSync(fd); } finally { closeSync(fd); }
  syncDirectory(dirname(path));
}

export function syncDirectory(path) {
  if (process.platform === "win32") return;
  const fd = openSync(path, "r"); try { fsyncSync(fd); } finally { closeSync(fd); }
}
