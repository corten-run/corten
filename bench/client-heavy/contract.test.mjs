import assert from "node:assert/strict";
import test from "node:test";
import { lockClosure } from "./contract.mjs";

const manifests = (root = "1.0.0") => ({ devDependencies: { esbuild: root } });
const lock = (root = "1.0.0") => ({ lockfileVersion: 3, packages: {
  "": { devDependencies: { esbuild: root } },
  "node_modules/esbuild": { version: root },
} });

test("lock closure requires an exact root pin shared by package.json and the lock", () => {
  assert.throws(() => lockClosure("corten", manifests("^1.0.0"), lock()), /root is not an exact version/);
  assert.throws(() => lockClosure("corten", manifests("1.0.1"), lock()), /root-version-differs-from-lock/);
});

test("lock closure refuses a missing non-optional dependency", () => {
  const packageLock = lock();
  packageLock.packages["node_modules/esbuild"].dependencies = { missing: "1.0.0" };
  assert.throws(() => lockClosure("corten", manifests(), packageLock), /missing-locked-dependency/);
});

test("lock closure resolves a nested dependency at the nearest node_modules", () => {
  const packageLock = lock();
  packageLock.packages["node_modules/esbuild"].dependencies = { shared: "2.0.0" };
  packageLock.packages["node_modules/shared"] = { version: "1.0.0" };
  packageLock.packages["node_modules/esbuild/node_modules/shared"] = { version: "2.0.0" };
  const paths = lockClosure("corten", manifests(), packageLock).dependencies.map(({ path }) => path);
  assert.deepEqual(paths, ["node_modules/esbuild", "node_modules/esbuild/node_modules/shared"]);
});
