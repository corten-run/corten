import assert from "node:assert/strict";
import test from "node:test";
import { lockClosure } from "./contract.mjs";

const manifest = (version = "1.0.0") => ({ devDependencies: { esbuild: version } });
const lock = (root = {}, packages = {}) => ({ packages: { "node_modules/esbuild": { version: "1.0.0", ...root }, ...packages } });

test("a root needs one exact version, the same in package.json and the lock", () => {
  assert.throws(() => lockClosure("corten", manifest("^1.0.0"), lock()), /root-not-pinned:esbuild/);
  assert.throws(() => lockClosure("corten", manifest("1.0.1"), lock()), /root-differs-from-lock:esbuild/);
});

test("only an optional dependency may be missing from the lock", () => {
  assert.throws(() => lockClosure("corten", manifest(), lock({ dependencies: { gone: "1" } })), /missing-from-lock:gone/);
  assert.throws(() => lockClosure("corten", manifest(), lock({ peerDependencies: { gone: "1" } })), /missing-from-lock:gone/);
  for (const optional of [{ optionalDependencies: { gone: "1" } },
    { peerDependencies: { gone: "1" }, peerDependenciesMeta: { gone: { optional: true } } }])
    assert.equal(lockClosure("corten", manifest(), lock(optional)).dependencies.length, 1);
});

test("a dependency resolves to the nearest copy, and a shared one to the top", () => {
  const { dependencies } = lockClosure("corten", manifest(), lock({ dependencies: { near: "2", "@s/top": "1" } }, {
    "node_modules/near": { version: "1.0.0" }, "node_modules/@s/top": { version: "1.0.0", dependencies: { near: "1" } },
    "node_modules/esbuild/node_modules/near": { version: "2.0.0", dependencies: { "@s/top": "1" } },
  }));
  assert.deepEqual(dependencies.map(({ path, version }) => `${path} ${version}`), ["node_modules/@s/top 1.0.0",
    "node_modules/esbuild 1.0.0", "node_modules/esbuild/node_modules/near 2.0.0", "node_modules/near 1.0.0"]);
});

test("a package linked from a folder is refused", () => {
  assert.throws(() => lockClosure("corten", manifest(), lock({ dependencies: { near: "1" } },
    { "node_modules/near": { resolved: "../near", link: true } })), /not-a-published-package:node_modules\/near/);
});
