import assert from "node:assert/strict";
import { readFileSync, statSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { buildOptions, documentMarkup, localRoot as root, options } from "./contract.mjs";
import { sha256 } from "./evidence.mjs";
import { matchesSolidRuntime, solidCompiler } from "./compiler.mjs";

const browserPackage = join(root, "bench/browser/package.json");
const require = createRequire(browserPackage);
export const workload = options(["retention"]).workload;

// Replace only the one-shot entry tail, never the component. Fail on drift rather
// than accidentally run a different lifecycle or evaluate a fresh module each cycle.
const oneShot = {
  react: ["const root = createRoot(document.getElementById(\"mount\"));",
    "window.clientMount = () => root.render(<App/>);", "window.clientDetach = () => root.unmount();"],
  remix: ["const root = createRoot(document.getElementById(\"mount\")!);",
    "window.clientMount = () => { root.render(<App/>); root.flush(); };", "window.clientDetach = () => root.dispose();"],
  vue: ["const app = createApp(App);", "window.clientMount = () => app.mount(document.getElementById(\"mount\"));",
    "window.clientDetach = () => app.unmount();"],
  svelte: ["let app;", "window.clientMount = () => { app = mount(App, { target: document.getElementById(\"mount\") }); };",
    "window.clientDetach = () => unmount(app);"],
  solid: ["let dispose;", "window.clientMount = () => { dispose = render(App, document.getElementById(\"mount\")); };",
    "window.clientDetach = () => dispose();"],
};
const factories = {
  react: "const root = createRoot(host); root.render(<App/>); return () => root.unmount();",
  remix: "const root = createRoot(host); root.render(<App/>); root.flush(); return () => root.dispose();",
  vue: "const app = createApp(App); app.mount(host); return () => app.unmount();",
  svelte: "const app = mount(App, { target: host }); return () => unmount(app);",
  solid: "return render(App, host);",
};

export function repeatableEntry(app, input) {
  const tail = "\n" + oneShot[app].join("\n");
  const source = input.replaceAll("\r\n", "\n").trimEnd();
  assert.ok(source.endsWith(tail) && source.indexOf(tail) === source.lastIndexOf(tail), `${app}: lifecycle bootstrap changed; review the diagnostic adapter`);
  return source.slice(0, -tail.length) + `\nwindow.retentionMount = (host) => { ${factories[app]} };\n`;
}

function generatedFile(dir, name) {
  const file = join(dir, name);
  const stat = statSync(file);
  assert.ok(stat.isFile() && stat.size <= 1024 ** 2, `invalid Corten generator asset: ${name}`);
  return readFileSync(file, "utf8");
}

export async function buildRetention(app, cortenGenerated) {
  const opts = buildOptions(app, root), [entry] = opts.entryPoints;
  const plugins = [];
  const solid = app === "solid" ? solidCompiler(browserPackage) : null;
  if (Object.hasOwn(oneShot, app)) plugins.push({ name: "repeatable-entry", setup(b) {
    b.onLoad({ filter: /\.(?:js|[jt]sx)$/ }, ({ path }) => {
      if (path !== entry) return;
      const source = repeatableEntry(app, readFileSync(path, "utf8"));
      return { contents: solid ? solid.transform(source, path) : source, resolveDir: dirname(path),
        loader: app === "react" ? "jsx" : app === "remix" ? "tsx" : "js" };
    });
  } });
  if (app === "vue") plugins.push({ name: "vue", setup(b) {
    b.onLoad({ filter: /\.vue$/ }, ({ path }) => {
      const sfc = require("vue/compiler-sfc"), { descriptor, errors } = sfc.parse(readFileSync(path, "utf8"), { filename: path });
      if (errors.length) throw errors[0];
      return { contents: sfc.compileScript(descriptor, { id: path, isProd: true, inlineTemplate: true }).content, loader: "js", resolveDir: dirname(path) };
    });
  } });
  if (app === "svelte") plugins.push({ name: "svelte", setup(b) {
    b.onLoad({ filter: /\.svelte$/ }, ({ path }) => ({ contents: require("svelte/compiler")
      .compile(readFileSync(path, "utf8"), { filename: path, generate: "client", css: "external" }).js.code, loader: "js", resolveDir: dirname(path) }));
  } });
  const { metafile, outputFiles } = await require("esbuild").build({ ...opts, plugins });
  if (app === "solid") {
    const inputs = new Map(Object.keys(metafile.inputs).map((path) => [path.replaceAll("\\", "/"),
      { sha256: sha256(readFileSync(join(root, path))) }]));
    assert.ok(matchesSolidRuntime(inputs), "unexpected Solid 2 runtime bytes");
  }
  if (app !== "corten") return { "index.html": documentMarkup(app, workload), "app.js": outputFiles[0].text };
  return { "index.html": documentMarkup(app, workload, generatedFile(cortenGenerated, "screen.html")),
    "client.js": outputFiles[0].text + "\n" + generatedFile(cortenGenerated, "client.footer.js"),
    "views.js": generatedFile(cortenGenerated, "views.js"), "runtime.js": readFileSync(join(root, "crates/corten/js/dist/corten.js"), "utf8") };
}
