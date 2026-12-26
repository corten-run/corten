// Shared invocation semantics only. Importing this module cannot build or run apps.
import assert from "node:assert/strict";
import { win32, posix, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { createClientWorkload } from "../workloads/client.mjs";
import { selectedApps } from "../workloads/registry.mjs";

export const comparisonProfile = "client-heavy-comparison-v1";
export const comparisonBlocks = 3;
export function measurementOrder() {
  const apps = selectedApps("client-heavy");
  // The planned roster rotates evenly; skips need not preserve actual positions.
  assert.equal(apps.length % comparisonBlocks, 0, "comparison needs equal planned rotation steps");
  return Array.from({ length: comparisonBlocks }, (_, block) => {
    const offset = block * apps.length / comparisonBlocks;
    return [...apps.slice(offset), ...apps.slice(0, offset)];
  });
}

export const localRoot = resolve(fileURLToPath(new URL("../../", import.meta.url)));
// Compiler and runtime package entry points actually loaded by build.mjs. These
// are dependency roots, not a statement that their installed closure is current.
export const candidateDependencies = Object.freeze(Object.fromEntries(Object.entries({
  corten: ["esbuild"], react: ["esbuild", "react", "react-dom"], vue: ["esbuild", "vue"],
  solid: ["@solidjs/compiler", "@solidjs/web", "esbuild", "solid-js"],
  svelte: ["esbuild", "svelte"], remix: ["esbuild", "remix"],
}).map(([app, roots]) => [app, Object.freeze(roots)])));

const exactVersion = /^(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)(?:-[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$/;
const dependencyFields = ["dependencies", "devDependencies", "optionalDependencies"];
const declaredVersion = (manifest, name) => dependencyFields.map((field) => manifest?.[field]?.[name]).find((value) => value !== undefined);

function resolveLockPackage(packages, from, name) {
  for (let directory = from; ; directory = posix.dirname(directory)) {
    const path = directory === "." ? `node_modules/${name}` : `${directory}/node_modules/${name}`;
    if (Object.hasOwn(packages, path)) return path;
    if (directory === ".") return null;
  }
}

export function lockClosure(app, packageJson, packageLock) {
  const roots = candidateDependencies[app];
  assert.ok(roots, `unknown Client Heavy app: ${app}`);
  const packages = packageLock?.packages;
  assert.ok(packageLock?.lockfileVersion === 3 && packages && typeof packages === "object", "invalid browser package lock");
  const lockRoot = packages[""];
  assert.ok(lockRoot && typeof lockRoot === "object", "missing browser package lock root");
  const dependencies = [], seen = new Map();
  const visit = (path, optional = false) => {
    if (!path) {
      if (optional) return;
      throw new Error("missing-locked-dependency");
    }
    if (seen.has(path)) {
      const index = seen.get(path);
      if (dependencies[index].optional && !optional) {
        dependencies[index].optional = false;
      } else return;
    }
    const record = packages[path];
    if (!record || record.link || typeof record.version !== "string") throw new Error("missing-locked-dependency");
    if (!seen.has(path)) seen.set(path, dependencies.length);
    const name = path.slice(path.lastIndexOf("node_modules/") + "node_modules/".length);
    if (!dependencies[seen.get(path)]) dependencies.push({ path, package: name, version: record.version, optional });
    const optionalDependencies = record.optionalDependencies ?? {};
    const peerDependencies = record.peerDependencies ?? {};
    const peerMeta = record.peerDependenciesMeta ?? {};
    const edges = new Map(Object.entries(record.dependencies ?? {}));
    for (const [dependency, range] of Object.entries(optionalDependencies)) edges.set(dependency, range);
    for (const [dependency, range] of Object.entries(peerDependencies)) edges.set(dependency, range);
    for (const dependency of edges.keys()) {
      const isOptional = Object.hasOwn(optionalDependencies, dependency) || peerMeta[dependency]?.optional === true;
      visit(resolveLockPackage(packages, path, dependency), isOptional);
    }
  };
  for (const root of roots) {
    const version = declaredVersion(packageJson, root);
    const lockVersion = declaredVersion(lockRoot, root);
    assert.ok(typeof version === "string" && exactVersion.test(version), `root is not an exact version: ${root}`);
    if (version !== lockVersion) throw new Error("root-version-differs-from-lock");
    const path = `node_modules/${root}`;
    if (packages[path]?.version !== version) throw new Error("root-version-differs-from-lock");
    visit(path);
  }
  return { app, roots: [...roots], dependencies };
}
export function options(args, root = localRoot) {
  const [round, profileFlag, profile, outFlag, out] = args;
  assert.ok(args.length === 5 && round === "remote" && profileFlag === "--profile" && profile === comparisonProfile
    && outFlag === "--out" && typeof out === "string" && out.length, "unknown Client Heavy invocation; use bench/remote.mjs");
  return { round, invocation: { argv: [...args], effective: { profile, out: resolve(root, out) } }, out: resolve(root, out), timeoutMs: 30000,
    settings: { maxCleanupMs: 2000, cleanupObservationMs: 100 },
    workload: createClientWorkload({ seed: 7, rowCount: 100, largeRowCount: 1000, appendCount: 100, dashboardCount: 200 }),
    measurementOrder: measurementOrder() };
}

// Names only, never values or hashes of potentially secret values.
export const configurationNames = (env) => Object.keys(env).filter((key) => /^(?:CARGO(?:_|$)|RUST|NODE_|ESBUILD_|BABEL_|BROWSERSLIST|PLAYWRIGHT_|LD_|DYLD_|CC$|CXX$|AR$|CFLAGS$|CXXFLAGS$|LDFLAGS$|PATH$|PATHEXT$|HOME$|USERPROFILE$|XDG_)/i.test(key)).sort();
export const sourceRoots = ["Cargo.toml", "Cargo.lock", "package.json", "package-lock.json", ".cargo", "rust-toolchain", "rust-toolchain.toml",
  "crates", "bench/client-heavy", "bench/browser", "bench/workloads", "bench/fullstack/inventory.mjs", "bench/marketplace/contract.mjs"];

export function buildOptions(app, root, platform = process.platform) {
  const path = platform === "win32" ? win32 : posix;
  const entry = app === "corten" ? "bench/browser/gen/src/bin/client.js" : `bench/client-heavy/apps/${app}.${["react", "solid"].includes(app) ? "jsx" : app === "remix" ? "tsx" : "js"}`;
  return { absWorkingDir: root, entryPoints: [path.join(root, entry)], bundle: true, format: "esm", minify: true, target: "es2022", write: false, metafile: true,
    // Corten's page has no import map: `corten-urls` resolves its imports to the files beside the bundle.
    conditions: ["browser", "production"], plugins: ["solid", "svelte", "vue"].includes(app) ? [app] : app === "corten" ? ["corten-urls"] : [], jsx: "automatic",
    jsxImportSource: app === "react" ? "react" : "remix/component",
    define: { "process.env.NODE_ENV": '"production"', __VUE_OPTIONS_API__: "true", __VUE_PROD_DEVTOOLS__: "false", __VUE_PROD_HYDRATION_MISMATCH_DETAILS__: "false" },
    external: [], nodePaths: [path.join(root, "bench/browser/node_modules")], logLevel: "silent" };
}

export function documentMarkup(app, workload, screen = "") {
  const fixture = JSON.stringify(workload).replaceAll("<", "\\u003c");
  const head = app === "corten"
    ? '<meta name="corten-scripts" content="./"><script type="module" src="./runtime.js"></script><script type="module" src="./client.js"></script>'
    : '<script type="module" src="./app.js"></script>';
  return `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>${app} client-heavy</title><link rel="icon" href="data:,"><script id="fixture" type="application/json">${fixture}</script>${head}</head><body><main id="mount"></main>${app === "corten" ? `<template id="screen-template">${screen}</template>` : ""}</body></html>`;
}
