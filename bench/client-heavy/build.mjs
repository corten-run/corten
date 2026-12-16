import { createRequire } from "node:module";
import { existsSync, readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { dirname, join, resolve, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { selectedApps } from "../workloads/registry.mjs";
import { Evidence, sha256, json, clock } from "./evidence.mjs";
import { collectCompiler, withCompilerTarget, solidCompiler, solidCompilerVersion, solidRuntimeFiles, solidRuntimePrefix, matchesSolidRuntime } from "./compiler.mjs";
import { buildOptions as fixedBuildOptions, documentMarkup } from "./contract.mjs";
import { evaluateLatestStable, latestStableSources, unsupportedSolidReason } from "../workloads/latest-stable.mjs";

export const here = dirname(fileURLToPath(import.meta.url));
export const root = resolve(here, "../..");
const browserPackage = join(root, "bench/browser/package.json");
const require = createRequire(browserPackage);
export { sha256 };
export function readLatestStable() {
  const input = Object.fromEntries(Object.entries(latestStableSources).map(([key, path]) => [key, readFileSync(join(root, path))]));
  const policy = evaluateLatestStable({ group: "client-heavy", ...input });
  if (!policy.valid || !Array.isArray(policy.candidates)) throw new Error("invalid-client-candidate-policy");
  return policy;
}
export function solidBuildPlugin(entry) {
  const compiler = solidCompiler(browserPackage);
  const plugin = { name: "solid", setup(b) {
    b.onLoad({ filter: /\.jsx$/ }, ({ path }) => {
      if (path !== entry) return;
      return { contents: compiler.transform(readFileSync(path, "utf8"), path), loader: "js" };
    });
    b.onLoad({ filter: /\.js$/, namespace: "file" }, ({ path }) => {
      const source = relative(root, path).replaceAll("\\", "/");
      if (!source.startsWith(solidRuntimePrefix)) return;
      const runtime = source.slice(solidRuntimePrefix.length);
      if (!Object.hasOwn(solidRuntimeFiles, runtime)) return;
      // Hand esbuild exactly the bytes we hash, rather than reopening them later.
      const contents = readFileSync(path);
      if (sha256(contents) !== solidRuntimeFiles[runtime])
        throw new Error(`modified Solid 2 runtime input ${runtime}; run npm --prefix bench/browser ci`);
      return { contents, loader: "js", resolveDir: dirname(path) };
    });
  } };
  return { plugin, receipt: { version: solidCompilerVersion, target: compiler.target, files: compiler.files } };
}
// Cargo resolves config-file paths from two levels above that file. This file
// lives under the fresh target's .cargo directory, next to the vendored sources.
export const vendorConfiguration = '[source.crates-io]\nreplace-with = "client-heavy-vendor"\n[source.client-heavy-vendor]\ndirectory = "vendor"\n';

export async function buildApps(workload, directory, cargo = "cargo", evidence = new Evidence(root, dirname(resolve(directory))),
  apps = Object.fromEntries(selectedApps("client-heavy").map((app) => [app, { outcome: "not-run", reason: "runner-failed-before-build" }])), policy = readLatestStable()) {
  const out = resolve(directory);
  mkdirSync(out, { recursive: true });
  writeFileSync(join(out, "workload.json"), json(workload));
  writeFileSync(join(out, "build.json"), json(apps));
  if (process.env.ESBUILD_BINARY_PATH) throw new Error("unbound-esbuild-binary");
  const { build, version } = require("esbuild");
  for (const app of selectedApps("client-heavy")) {
    const candidate = policy.candidates.find((row) => row.app === app);
    if (candidate?.status === "unsupported") {
      apps[app] = { outcome: "not-run", reason: unsupportedSolidReason };
      writeFileSync(join(out, "build.json"), json(apps));
      continue;
    }
    const dir = join(out, app);
    mkdirSync(dir, { recursive: true });
    const startedAt = clock();
    try {
      let entry = join(here, "apps", `${app}.${app === "react" || app === "solid" ? "jsx" : app === "remix" ? "tsx" : "js"}`);
      let screen = "", footer = "";
      const plugins = [];
      let solid, lockSha256;
      const versions = {};
      const installed = new Set();
      for (const { path, package: name, version } of candidate.dependencies) {
        const file = join(dirname(browserPackage), path, "package.json");
        if (!existsSync(file)) continue; // Platform-specific optional packages.
        const manifest = JSON.parse(readFileSync(file));
        if (manifest.name !== name || manifest.version !== version) throw new Error("installed-package-differs-from-lock");
        installed.add("bench/browser/" + path);
        if (candidate.roots.includes(name) && path === "node_modules/" + name) versions[name] = version;
      }
      if (!candidate.roots.every((name) => Object.hasOwn(versions, name))) throw new Error("missing-locked-package");
      if (version !== versions.esbuild) throw new Error("esbuild-version-differs-from-lock");
      if (app === "corten") {
        const input = [relative(root, join(out, "workload.json")).replaceAll("\\", "/"), relative(root, dir).replaceAll("\\", "/")];
        const target = resolve(evidence.out + ".compiler");
        if (dirname(target) !== dirname(evidence.out)) throw new Error("unsafe-compiler-target");
        const manifest = "bench/browser/gen/Cargo.toml";
        await withCompilerTarget(target, async () => {
          const vendor = join(target, "vendor");
          const vendored = await evidence.tool(cargo, ["vendor", "--versioned-dirs", "--manifest-path", manifest, vendor], "cargo-vendor");
          if (vendored.receipt.status !== 0) throw new Error("native-corten-vendor-failed");
          const lock = await evidence.file(root, "bench/browser/gen/Cargo.lock");
          const vendorConfig = join(target, ".cargo", "config.toml");
          mkdirSync(dirname(vendorConfig));
          writeFileSync(vendorConfig, vendorConfiguration);
          const flags = ["--locked", "--offline", "--config", vendorConfig, "--manifest-path", manifest];
          const metadata = await evidence.tool(cargo, ["metadata", "--format-version", "1", ...flags], "cargo-metadata");
          if (metadata.receipt.status !== 0) throw new Error("native-corten-metadata-failed");
          const built = await evidence.tool(cargo, ["run", ...flags, "--release", "--message-format=json",
            "--target-dir", join(target, "build"), "--bin", "client", "--", ...input], "cargo-run");
          writeFileSync(join(dir, "build.log"), Buffer.concat([built.stdout, built.stderr]));
          if (built.receipt.status !== 0) throw new Error("native-corten-build-failed");
          await collectCompiler(join(target, "build"), metadata, built.stdout, root);
          if (lock.sha256 !== (await evidence.file(root, "bench/browser/gen/Cargo.lock")).sha256)
            throw new Error("cargo-lock-changed-during-build");
          lockSha256 = lock.sha256;
        });
        entry = join(root, "bench/browser/gen/src/bin/client.js");
        screen = readFileSync(join(dir, "screen.html"), "utf8");
        footer = readFileSync(join(dir, "client.footer.js"), "utf8");
        writeFileSync(join(dir, "runtime.js"), readFileSync(join(root, "crates/corten/js/dist/corten.js")));
        // The page has no import map: the bundle imports the runtime and the views beside it.
        plugins.push({ name: "corten-urls", setup(b) {
          b.onResolve({ filter: /^corten(?:\/views)?$/ }, ({ path }) => ({ path: path === "corten" ? "./runtime.js" : "./views.js", external: true }));
        } });
      }
      if (app === "solid") {
        if (!candidate?.latestStableEligible) throw new Error("solid-2-compiler-policy-not-satisfied");
        solid = solidBuildPlugin(entry); plugins.push(solid.plugin);
      }
      if (app === "svelte") plugins.push({ name: "svelte", setup(b) {
        b.onLoad({ filter: /\.svelte$/ }, ({ path }) => ({ contents: require("svelte/compiler").compile(readFileSync(path, "utf8"), { filename: path, generate: "client", css: "external" }).js.code, loader: "js", resolveDir: dirname(path) }));
      } });
      if (app === "vue") plugins.push({ name: "vue", setup(b) {
        b.onLoad({ filter: /\.vue$/ }, ({ path }) => {
          const sfc = require("vue/compiler-sfc"), { descriptor, errors } = sfc.parse(readFileSync(path, "utf8"), { filename: path });
          if (errors.length) throw errors[0];
          return { contents: sfc.compileScript(descriptor, { id: path, isProd: true, inlineTemplate: true }).content, loader: "js", resolveDir: dirname(path) };
        });
      } });
      const buildOptions = { ...fixedBuildOptions(app, root), entryPoints: [entry], plugins };
      const result = await build(buildOptions);
      const inputs = Object.keys(result.metafile.inputs).sort().map((path) => ({ path: relative(root, resolve(root, path)).replaceAll("\\", "/"), sha256: sha256(readFileSync(resolve(root, path))) }));
      if (solid && !matchesSolidRuntime(new Map(inputs.map((input) => [input.path, input]))))
        throw new Error("missing or modified Solid 2 runtime inputs; run npm --prefix bench/browser ci");
      const local = new Set([relative(root, entry).replaceAll("\\", "/"), "bench/client-heavy/apps/input.js"]);
      if (app === "svelte" || app === "vue") local.add(`bench/client-heavy/apps/${app}.${app}`);
      const bundled = new Set();
      // Compiler modules do not appear in esbuild's browser metafile. Check the
      // actual Node resolution too, including dependencies of compiler wrappers.
      const compilers = new Set([require.cache[require.resolve("esbuild")]]);
      if (app === "vue") compilers.add(require.cache[require.resolve("vue/compiler-sfc")]);
      if (app === "svelte") compilers.add(require.cache[require.resolve("svelte/compiler")]);
      if (solid) compilers.add(require.cache[require.resolve("@solidjs/compiler")]);
      for (const mod of compilers) {
        const path = relative(root, mod.filename).replaceAll("\\", "/");
        if (!installed.has(path.match(/^(.+\/node_modules\/(?:@[^/]+\/)?[^/]+)\//)?.[1]))
          throw new Error("unexpected-native-compiler-input");
        for (const child of mod.children) compilers.add(child);
      }
      for (const { path } of inputs) {
        if (local.delete(path)) continue;
        const pkg = path.match(/^(.+\/node_modules\/(?:@[^/]+\/)?[^/]+)\//)?.[1];
        if (!installed.has(pkg)) throw new Error("unexpected-native-framework-input");
        bundled.add(pkg);
      }
      if (local.size || !candidate.roots.every((name) => name === "esbuild" || name === "@solidjs/compiler"
        || bundled.has("bench/browser/node_modules/" + name))) throw new Error("missing-native-framework-input");
      const code = result.outputFiles[0].text + "\n" + footer;
      const bundle = app === "corten" ? "client.js" : "app.js";
      writeFileSync(join(dir, bundle), code);
      writeFileSync(join(dir, "index.html"), documentMarkup(app, workload, screen));
      apps[app] = { outcome: "built", startedAt, endedAt: clock(), versions,
        ...(solid ? { solidCompiler: solid.receipt } : {}), ...(lockSha256 ? { lockSha256 } : {}),
        artifacts: Object.fromEntries(["index.html", bundle, ...(app === "corten" ? ["runtime.js", "views.js"] : [])]
          .map((name) => [name, sha256(readFileSync(join(dir, name)))])) };
    } catch (error) {
      apps[app] = { outcome: "failed", reason: "native-build-failed", diagnosticSha256: sha256(String(error)) };
      writeFileSync(join(dir, "failure.log"), String(error));
    }
    writeFileSync(join(out, "build.json"), json(apps));
  }
  writeFileSync(join(out, "build.json"), json(apps));
  return apps;
}
