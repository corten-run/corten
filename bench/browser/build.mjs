// Compiler controls and the declarations used by jsconfig.json. No measurement driver.
import { build } from "esbuild";
import { transformAsync } from "@babel/core";
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const out = join(here, "out");
const solidLegacy = { "solid-js": "solid-js-legacy" };

/** @param {{ generate: "dom" | "ssr", hydratable?: boolean }} options */
const solidJsx = (options) => ({
  name: "solid-jsx",
  setup(b) {
    b.onLoad({ filter: /\.jsx$/ }, async (args) => {
      const source = readFileSync(args.path, "utf8");
      // The exact options from babel-preset-solid 1.9.19, without its Solid 1
      // peer on the install shared with the dedicated Solid 2 candidate.
      const solid1Options = {
        moduleName: "solid-js/web", generate: "dom", contextToCustomElements: true, wrapConditionals: true,
        builtIns: ["For", "Show", "Switch", "Match", "Suspense", "SuspenseList", "Portal", "Index", "Dynamic", "ErrorBoundary"],
        ...options,
      };
      const result = await transformAsync(source, { filename: args.path, cwd: here, plugins: [["babel-plugin-jsx-dom-expressions", solid1Options]] });
      return { contents: result.code, loader: "js" };
    });
  },
});

function serverBuildOptions(entry, plugins = [], jsxImportSource = "remix/component") {
  const outfile = join(out, "_server", entry.replace(/[\\/]/g, "_") + ".mjs");
  const define = { "process.env.NODE_ENV": '"production"' };
  return { entryPoints: [join(here, entry)], bundle: true, format: "esm", platform: "node", conditions: ["production"], outfile, plugins, jsx: "automatic", jsxImportSource, define,
    ...(entry.startsWith("apps/solid/") ? { alias: solidLegacy } : {}),
    // A CommonJS package (react-dom/server) bundled into ESM still requires Node's built-ins.
    banner: { js: 'import { createRequire as __cr } from "node:module"; const require = __cr(import.meta.url);' }, nodePaths: [join(here, "node_modules")], logLevel: "error" };
}
function clientBuildOptions(app, dir) {
  return {
    entryPoints: [join(here, app.entry)],
    bundle: true, format: "esm", minify: process.env.MINIFY !== "0", target: "es2022", legalComments: "none", write: false,
    outfile: join(dir, "app.js"),
    // As Vite builds for production: packages' "production" exports, not runtime dev checks.
    conditions: ["browser", "production"],
    alias: { "corten/state": join(here, "apps", "shared", "state.js"), "corten/solid": join(here, "apps", "solid-h", "solid.js"),
      ...(["solid", "solid-h", "solid-ssr", "dashboard-solid"].includes(app.name) ? solidLegacy : {}) },
    jsx: "automatic", jsxImportSource: app.jsxImportSource ?? "remix/component",
    define: { "process.env.NODE_ENV": '"production"' },
    plugins: app.plugins ?? [],
    nodePaths: [join(here, "node_modules")],
  };
}
const legacySolidServer = ["apps/solid/server.jsx", [solidJsx({ generate: "ssr", hydratable: true })]];
const legacySolidHydrate = { name: "solid-ssr", entry: "apps/solid/hydrate.jsx", plugins: [solidJsx({ generate: "dom", hydratable: true })] };
const legacySolidHandwritten = { name: "solid-h", entry: "apps/solid-h/app.js" };
if (process.argv[2] === "--check-legacy-solid") {
  // Compile the existing entries with the production options, without running
  // Cargo, rendering pages or writing to the historical builder's out tree.
  const inputs = {};
  for (const [name, options] of [
    ["server", serverBuildOptions(...legacySolidServer)],
    ...[legacySolidHydrate, legacySolidHandwritten].map((app) => [app.name, clientBuildOptions(app, join(out, app.name))]),
  ]) {
    const { metafile } = await build({ ...options, absWorkingDir: here, write: false, metafile: true });
    inputs[name] = Object.keys(metafile.inputs).sort();
  }
  writeFileSync(1, JSON.stringify(inputs) + "\n");
  process.exit(0);
}

// The rows the server renders on the server-rendered pages, with the apps' own generator.
const { label, nextId } = await import("./apps/shared/labels.js");
const initial = Array.from({ length: 1000 }, () => ({ id: nextId(), label: label() }));
// The view apps' pages come from Rust: html! renders them and #[component(view)] generates the
// Row class they import as corten/views (gen/, a crate outside the workspace).
const gen = join(out, "_gen");
mkdirSync(gen, { recursive: true });
writeFileSync(join(gen, "rows.json"), JSON.stringify(initial));
execFileSync("cargo", ["run", "-q", "--release", "--manifest-path", join(here, "gen", "Cargo.toml"), "--bin", "corten-bench-gen", "--", join(gen, "rows.json"), join(gen, "view")], { stdio: "inherit" });
