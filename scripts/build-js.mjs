// Builds the client code the corten crate embeds, from the sources in crates/corten/js:
//   dist/corten.js  the runtime, minified (the source keeps its comments; browsers get none)
//   dist/handlers.js the same runtime without navigation, form submits, patches, live fragments,
//                   feeds and part reads: what Corten serves in its place to a page that says
//                   `<Corten handlers />` (corten::script::Runtime)
//   dist/format.js  numbers, money and dates for a script (a `%{..}` handler argument): a module of
//                   its own, which only pages whose handlers take a format load
//   dist/field.js   finds the control a handler is given for a form field (a `~` handler argument):
//                   a module of its own, which only pages whose handlers take a field load
//   dist/upload.js  a multipart submit by XMLHttpRequest, for its progress: a module of its own,
//                   which only pages with a form that has an on:corten:progress handler load
//   dist/part.js    the reads of the parts a page waits for (ReadAgain::now): a module of its own,
//                   served beside the runtime, which only pages that draw such a part load
//   dist/commands.js what a button's `command` does to a dialog or popover: a module of its own, served
//                   beside the runtime, which only a browser without Invoker Commands loads
//   dist/keys.js    shortcut() for a page-wide shortcut (`corten/keys`): a module of its own, which
//                   only apps whose scripts import it serve, preloaded with those scripts
//   dist/read.js    read() of a screen's typed data (`corten/read`): a module of its own, served
//                   and preloaded as keys.js is
//   dist/view.js    rows() and the helpers of the generated view classes, which Corten puts at
//                   the start of an app's corten/views module (one script: no extra request)
//   dist/host.js    corten/host as a page gets it: the same functions, doing nothing (a page is
//                   not framed by an MCP Apps host)
//   dist/embed.js   the handlers runtime and corten/host with `EMBED` true, as one expression: the
//                   start of the one script of a view's document an agent tool serves
//                   (agent::Ui::view), which puts the view's modules in after it
// esbuild bundles, lowers to ES2022 and minifies each file; terser minifies its output again,
// about 3.6% smaller after compression and a little smaller before it (docs/design.md#choice-runtime-terser).
// `node scripts/build-js.mjs --check` fails when a built file is not what its source builds to, or
// when the runtime's size in README.md ("A(n) <size> KB (gzip) runtime") is not the built file's,
// which a build writes there and on the example site (scripts/lib/readme-size.mjs), or when a size a guide gives for one of the
// script modules is not the built file's, which a build writes too (scripts/lib/module-sizes.mjs).
import { build } from "esbuild";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { minify } from "terser";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { gzipped, keep, keepSiteSize } from "./lib/readme-size.mjs";
import { keepSizes } from "./lib/module-sizes.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const js = join(root, "crates", "corten", "js");
const check = process.argv.includes("--check");
const common = { bundle: true, format: "esm", minify: true, target: "es2022", legalComments: "none", write: false };
/** terser's settings: an ES module, so its top-level names are mangled too. */
const terse = { module: true, ecma: 2022, compress: { passes: 2 } };
/**
 * The runtime's `FULL` (full.js) as a constant of the build: the import goes and esbuild defines
 * the name, so it drops each branch the constant decides as it parses, and the code only those
 * branches use. An imported constant is folded too late for that.
 * @param {boolean} full @param {boolean} [embed] `EMBED` (full.js), the same way
 */
const buildAs = (full, embed = false) => ({
  define: { FULL: String(full), EMBED: String(embed) },
  plugins: [
    {
      name: "full",
      setup(/** @type {import("esbuild").PluginBuild} */ build) {
        build.onLoad({ filter: /[\\/](corten|host)\.js$/ }, ({ path }) => ({
          contents: readFileSync(path, "utf8").replace(/^import \{ (EMBED, FULL|EMBED) \} from "\.\/full\.js";$/m, ""),
          loader: "js",
        }));
      },
    },
  ],
});
/**
 * A built module as the parts of an expression: its body without esbuild's export list at the
 * end, the names it exports, and each as an object's field (`name:local`).
 * @param {string} name @param {string} text
 */
const expression = (name, text) => {
  const exports = /export\{([^}]*)\};?\s*$/.exec(text);
  if (!exports) throw new Error(`${name}: expected esbuild's export list at the end`);
  const pairs = exports[1].split(",").map((p) => p.trim().split(/\s+as\s+/));
  return {
    names: pairs.map(([local, as]) => as ?? local),
    fields: pairs.map(([local, as]) => `${as ?? local}:${local}`),
    body: text.slice(0, exports.index),
  };
};
const outputs = [
  {
    name: "corten.js",
    entryPoints: [join(js, "corten.js")],
    banner: { js: "// Corten runtime (MIT). Built from crates/corten/js/corten.js by scripts/build-js.mjs; do not edit." },
    ...buildAs(true),
  },
  {
    // The same source with `FULL` false, so the build leaves out navigation, form submits,
    // patches, live fragments, feeds and part reads: the runtime Corten serves a page that says
    // `<Corten handlers />` (corten::script::Runtime).
    name: "handlers.js",
    entryPoints: [join(js, "handlers.js")],
    banner: { js: "// Corten runtime for handlers and views (MIT). Built from crates/corten/js/handlers.js by scripts/build-js.mjs; do not edit." },
    ...buildAs(false),
    // esbuild keeps the source's `/* @__PURE__ */` marks only when it leaves whitespace and names
    // to terser, which needs them to drop the element readers only the rest uses (`getter(..)`).
    minify: false,
    minifySyntax: true,
  },
  {
    name: "format.js",
    entryPoints: [join(js, "format.js")],
    banner: { js: "// Corten script formats (MIT). Built from crates/corten/js/format.js by scripts/build-js.mjs; do not edit." },
  },
  {
    name: "field.js",
    entryPoints: [join(js, "field.js")],
    banner: { js: "// Corten fields (MIT). Built from crates/corten/js/field.js by scripts/build-js.mjs; do not edit." },
  },
  {
    name: "upload.js",
    entryPoints: [join(js, "upload.js")],
    banner: { js: "// Corten upload (MIT). Built from crates/corten/js/upload.js by scripts/build-js.mjs; do not edit." },
  },
  {
    name: "part.js",
    entryPoints: [join(js, "part.js")],
    banner: { js: "// Corten part reads (MIT). Built from crates/corten/js/part.js by scripts/build-js.mjs; do not edit." },
  },
  {
    name: "commands.js",
    entryPoints: [join(js, "commands.js")],
    banner: { js: "// Corten button commands (MIT). Built from crates/corten/js/commands.js by scripts/build-js.mjs; do not edit." },
  },
  {
    name: "keys.js",
    entryPoints: [join(js, "keys.js")],
    banner: { js: "// Corten keys (MIT). Built from crates/corten/js/keys.js by scripts/build-js.mjs; do not edit." },
  },
  {
    name: "read.js",
    entryPoints: [join(js, "read.js")],
    banner: { js: "// Corten read (MIT). Built from crates/corten/js/read.js by scripts/build-js.mjs; do not edit." },
  },
  {
    name: "view.js",
    entryPoints: [join(js, "view.js")],
    // Not a module: corten::script::views_module puts the generated classes after it, in the
    // same module, and they call its helpers by name. Its exports become those names.
    wrap: (text) => {
      const { names, fields, body } = expression("view.js", text);
      return `// The app's views (#[component(view)]), generated by Corten. rows() and the helpers: built from crates/corten/js/view.js.\nconst{${names.join(",")}}=(()=>{${body}return{${fields.join(",")}}})();\n`;
    },
  },
  {
    // The handlers runtime and corten/host for a document that holds its scripts inline, as one
    // expression whose value is its exports (`__corten`): Corten writes it at the start of the
    // document's one script, then each of the view's modules (crates/corten/src/agent/view.rs).
    name: "embed.js",
    entryPoints: [join(js, "embed.js")],
    ...buildAs(false, true),
    minify: false,
    minifySyntax: true,
    wrap: (text) => {
      const { fields, body } = expression("embed.js", text);
      if (/\bimport\b\s*[("'{*]|import\.meta/.test(body)) throw new Error("embed.js: an inline script can import nothing and has no URL of its own");
      return `// Corten runtime for an MCP App view (MIT). Built from crates/corten/js/embed.js.\nconst __corten=(()=>{${body}return{${fields.join(",")}}})();\n`;
    },
  },
  {
    // corten/host as a page gets it, where it does nothing: the bridge runs in embed.js alone.
    name: "host.js",
    entryPoints: [join(js, "host.js")],
    banner: { js: "// Corten host (MIT). Built from crates/corten/js/host.js by scripts/build-js.mjs; do not edit." },
    ...buildAs(false, false),
  },
];

let stale = 0;
/** The runtime as built now, not as dist/ has it. */
let runtime = "";
/** Each file as built now, by name. */
/** @type {Record<string, string>} */
const built = {};
for (const { name, wrap, banner, ...options } of outputs) {
  const out = join(js, "dist", name);
  const result = await build({ ...common, ...options, outfile: out });
  const code = /** @type {string} */ ((await minify(result.outputFiles[0].text, terse)).code);
  const text = wrap ? wrap(code) : `${banner?.js ?? ""}\n${code}\n`;
  if (name === "corten.js") runtime = text;
  built[name] = text;
  let current = "";
  try {
    current = readFileSync(out, "utf8");
  } catch {}
  if (check) {
    if (current !== text) {
      console.error(`${out} is stale: run npm run build:js`);
      stale += 1;
    }
  } else {
    writeFileSync(out, text);
    console.log(`${out}: ${text.length} B, ${gzipped(text)} B gzip`);
  }
}
const readme = join(root, "README.md");
const before = readFileSync(readme, "utf8");
const kept = keep(before, gzipped(runtime), check);
if (kept.error) {
  console.error(`${readme}: ${kept.error}`);
  stale += 1;
} else if (kept.text !== undefined) {
  if (!check && kept.text !== before) writeFileSync(readme, kept.text);
  const path = join(root, "examples", "corten-site", "src", "surface.rs");
  const site = readFileSync(path, "utf8");
  const copy = keepSiteSize(site, kept.text, check);
  if (copy.error) {
    console.error(`${path}: ${copy.error}`);
    stale += 1;
  } else if (!check && copy.text !== undefined && copy.text !== site) writeFileSync(path, copy.text);
}
for (const dir of [join(root, "docs", "guide"), join(root, "skills", "corten", "references")]) {
  for (const file of readdirSync(dir).filter((f) => f.endsWith(".md"))) {
    const path = join(dir, file);
    const guide = readFileSync(path, "utf8");
    const sizes = keepSizes(guide, built, check);
    for (const error of sizes.errors) console.error(`${path}: ${error}`);
    stale += sizes.errors.length;
    if (!check && sizes.text !== guide) writeFileSync(path, sizes.text);
  }
}
process.exit(stale ? 1 : 0);
