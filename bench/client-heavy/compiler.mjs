import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { closeSync, constants, existsSync, fstatSync, lstatSync, mkdirSync, mkdtempSync, openSync, readFileSync, realpathSync, renameSync, rmdirSync } from "node:fs";
import { readdir, readFile, rm } from "node:fs/promises";
import { createRequire } from "node:module";
import { basename, dirname, join, posix, win32, resolve } from "node:path";

export const solidCompilerVersion = "2.0.5";
const compilerPackage = "@solidjs/compiler";
const entry = `${compilerPackage}/index.js`;
const entrySha256 = "5322fd7863ab1e4805583f912b7092d949f5a93ed66bdb974ec803bea9582c7d";
// SHA-256 of package.json extracted from the integrity-verified npm archives.
// esbuild doesn't include these resolution and tree-shaking inputs in its metafile.
const manifests = {
  "solid-js/package.json": "7183c4f7c66fbbce299f0f918e50ab79a38b2f1b08c4143ef83be886455ded0e",
  "@solidjs/web/package.json": "22c391dbd433a6866462016ad796df3fc66e9d79bcd21b69e0ac7e1f513c50a0",
  "@solidjs/signals/package.json": "e1aa31f87aad49988f89d6c870037b355ce19b4ca8bc60c0c3bb97a938b73fb4",
  [`${compilerPackage}/package.json`]: "1274bafde1be4843d1d4b8d565dce99fe96227b98bee1da5d80a7d6f9452aa7d",
  "@solidjs/compiler-darwin-arm64/package.json": "767f57c5ce2832c25e68e73efaa6d3fff4255507e850e63c507a28ed2af725d4",
  "@solidjs/compiler-darwin-x64/package.json": "7ec1114dc974e20377e09c233f1bb6e1b8bac1f85331f8028fea76ddc50cb505",
  "@solidjs/compiler-linux-arm64-gnu/package.json": "6626ca722f44242d768c572959ad272f9a22737b7e16148f14c7b5dd6b1ca9ef",
  "@solidjs/compiler-linux-x64-gnu/package.json": "d869434da43056c7e016e6486bd2d2c0f560b6ab813df2dae2be160bc0fb370a",
  "@solidjs/compiler-win32-x64-msvc/package.json": "ed99b05a921a5b3f4e7268ad4f27079e861ff24f196381c61565630a733e5d9a",
};
// Archive SRI (base64 SHA-512) and unpacked addon SHA-256.
const bindings = {
  "darwin-arm64": ["tLgxHCOfuNcRqbxKyEKIlzKz5hHQajt3zhmQwgV+i4tMSYS/ZrYvToqn3lXC1NUy6jiXZnZeNvwr1b3MJ7Bokw==", "9d52fedeaec3ad9d1b2483ea84ff7ba3e8b67e41f496244364f1050060d5dea3"],
  "darwin-x64": ["soGqg/6gBBlrJyu6E95RFPANth7j//sUZQJV5i/3GtRnecQVOLEd3BkcOrsLkoozrnPZPxBiU90vG7nwwvnIbA==", "2b67fb83184531c32fb205de28c917b386844d8d6fef681b7b5cc002f1b32e12"],
  "linux-arm64-gnu": ["RD0mn/s7sZUiIr2eCTVlAlXsbtaWPQABimjMNiDvoATF1gAaTCKlIqyO8V8/6pwcGQID5hgL0gvOyIDuXXAErA==", "51515638f06d4959d43a15dd2f9938fefd1271b4ada3fc5f950eec4cceb94a2b"],
  "linux-x64-gnu": ["qYiN1Vjh0HErPfRM/IvGoklM1sXTqc5F+s2d1sl97lKmc3K2osf2qiICRK3p6g89sMVRefmvqGnNUobJwHLVjg==", "b7bb1c80fa5b8b7d4e56b059418e9be0af2e133a0b915444530c3259cccf30b4"],
  "win32-x64-msvc": ["E4YFGvCf62gy2l9N918RKFbOZKxIFU567gByGzNn5cxbj1trASiQXB7m6QL9LMhbO2rBANrTCvwi+FUTzfawOw==", "274a0c57c02779bb0e4529a1418f4dee0122361bbd8cc3644e1d26c6f618f9f0"],
};
export const solidCompilerArchives = Object.freeze(Object.fromEntries(Object.entries(bindings)
  .map(([target, [integrity]]) => {
    // Confirmed against the unpacked manifests: only the GNU bindings have libc.
    const [os, cpu, abi] = target.split("-");
    return [`${compilerPackage}-${target}`, { integrity: `sha512-${integrity}`,
      os: [os], cpu: [cpu], ...(abi === "gnu" ? { libc: ["glibc"] } : {}) }];
  })));
// The dedicated adapter's esbuild production input inventory, hashed from the
// verified npm archives of solid-js, @solidjs/web and @solidjs/signals (2.0.6).
export const solidRuntimeFiles = Object.freeze({
  "@solidjs/signals/dist/prod/affects-marks.js": "53ee0a8dfdd70f42232683f54d6292d87a05e9643e236fc5a69cb6a7af5281df",
  "@solidjs/signals/dist/prod/affects.js": "488aadb330d48f792f4838768aa0038f2bed33175cd50e83976d3244bfb1cb98",
  "@solidjs/signals/dist/prod/boundaries.js": "9f1fad5155a2a070e580d4419672330e0ad1540ebf4016b540aa97d12d959f89",
  "@solidjs/signals/dist/prod/core/action.js": "4f8e72e95b119eca28dc2f2b16b43694b584d5960df03f542917f73b5f7142bd",
  "@solidjs/signals/dist/prod/core/async.js": "0de684c3a7a32fdb01533dbbbd00d5e4ad5d5c7af571d37d04247028d1c3ef3f",
  "@solidjs/signals/dist/prod/core/attribution-hooks.js": "4cd5ff261587479501967d9e51edfb3fb975973a581a5905b46ab3d9f0dd1149",
  "@solidjs/signals/dist/prod/core/constants.js": "28424557e81e46511fb5896808bafdc84ff5d7ffa6cd99a37b1082f78fa6af91",
  "@solidjs/signals/dist/prod/core/context.js": "966b4f6f56b294d0f22ed9893f935934600ebd749122e9696b8b01de0279b988",
  "@solidjs/signals/dist/prod/core/copies.js": "4d661dc0a656d3a716f16517187ef920806381dd6fb4644af5835ead8e7a8829",
  "@solidjs/signals/dist/prod/core/core.js": "21a883fedb49432b2094db625250a445628dada6e7be23891ff7d6a7b609df91",
  "@solidjs/signals/dist/prod/core/dev.js": "0bb6aaaafa1575988b9d35772ba5fd9c21bf19fb86f3c52d4d2b8f533a4d3dc3",
  "@solidjs/signals/dist/prod/core/effect.js": "33966e92db415564b4f889ba8752998940a703c5401024fafb4122ae7b6497df",
  "@solidjs/signals/dist/prod/core/error-hooks.js": "a75d38035570fc4f6e95dcb936f65aae5611e99b8c6b4cb5ae508af850e7b238",
  "@solidjs/signals/dist/prod/core/error.js": "ca7862a93512664562cc5995f3a52b221e66067c7d8b720fac8ff4405b266f44",
  "@solidjs/signals/dist/prod/core/external.js": "9a319ccc828ed81d0b8a85292abeaa6f561297c050612a673d9fb9e958ca985a",
  "@solidjs/signals/dist/prod/core/graph.js": "f9dd770967c7cc76c57a71dc7e9c6dc52e2d4b1d64c75d39b9189147d1c7c890",
  "@solidjs/signals/dist/prod/core/guesses.js": "b2fcf415459b7f53b0506cfa30096cbde9b346d5562dab90346724803dc77271",
  "@solidjs/signals/dist/prod/core/heap.js": "52f71dfbd86d6aa80e7dffccdb7bd5aae4b1e8c3b513643221a804ee8c41a440",
  "@solidjs/signals/dist/prod/core/identities.js": "9aa009af39ebcb038203bf37b55235a84f3160eb1312c04501c45ec161eae7b6",
  "@solidjs/signals/dist/prod/core/invariants.js": "7bdaa332c1eee52cd5c8a7f3f7f9e19bfcb99673af176ed38923adc6c85c53dd",
  "@solidjs/signals/dist/prod/core/lanes.js": "834cdc8e2ee0f2c069983d5a0c36a9ec0a46e59c89854ca9757c1f4d36abe0a2",
  "@solidjs/signals/dist/prod/core/owner.js": "bb5b9cde8fc0e3814a741d6dd7f27e77d34715086f484c02ffe7071a61d03d31",
  "@solidjs/signals/dist/prod/core/scheduler.js": "3a388382b13b783872ec3d07ce3e1be363833fe890d9289fabf567845dd72043",
  "@solidjs/signals/dist/prod/core/truth.js": "85ec33a67a271a355cf035a74ffa59992be0d0a8b7ed8840a50db3bf26cee044",
  "@solidjs/signals/dist/prod/core/verdict.js": "dfc66a914728c3d6024e5332de056d50f68c0d1f82f1828a52b5f5cb629d87dd",
  "@solidjs/signals/dist/prod/deferred.js": "ac38cee247f50d85372d674f2dd52370f0a4b5d5a25962022bdb36225419c67f",
  "@solidjs/signals/dist/prod/flatten.js": "906a0a68ebb9fe3dac2275fe150e65d24bf6f8b8a08442652a1589626cf7b5fc",
  "@solidjs/signals/dist/prod/from.js": "7f5e51e3f89f325aae8dbce5951cb3f53e0436635e88fa97e6d010a6807320c2",
  "@solidjs/signals/dist/prod/index.js": "aa0e6541e1491099332abc0f23a7ae117aeef49c714c6609fdce8151208390cf",
  "@solidjs/signals/dist/prod/map.js": "7a0d2b4e069ad17a95e177cddce37a9bba58925887e83b95abb81a444f3f42eb",
  "@solidjs/signals/dist/prod/reveal.js": "856d6ed338de4470624a42f86779fafef9dacc2229cfcafd479514aa6f09cea4",
  "@solidjs/signals/dist/prod/signals.js": "fc69b3ef154c2af2cf7d20d5ef33e5fff0f7a5dec6578b07e8e68bc7e7a62057",
  "@solidjs/signals/dist/prod/store/affects.js": "3321274347ccfcfb5a74b4305ce536de88fdb786762fa2cd2e66d08de4d4cff3",
  "@solidjs/signals/dist/prod/store/edges.js": "604e6d65038ae40efd477b551de583bf98f57511d4d96ec3d6cdc0ab8cf123b7",
  "@solidjs/signals/dist/prod/store/hooks.js": "1fcf26de1066cc72c9760350ec6d86ea447e58c117d3a414d8b0648fb8e8e7a1",
  "@solidjs/signals/dist/prod/store/index.js": "da6afcb69f16ddacadd02685bca20f77fabb8617b976f9919e4b6aeef1b28016",
  "@solidjs/signals/dist/prod/store/list.js": "b67340dac447ae84d7c1e13a22db9bb40ad582426c6299c2e3104ba0911f9df7",
  "@solidjs/signals/dist/prod/store/optimistic.js": "39fd004235e564bed2b49ccbd13be675ac37129ae0ad6f22394cc7afefa71e1a",
  "@solidjs/signals/dist/prod/store/parents.js": "0d51d42be7c325496b266fde3ec8fd14e0b392dec98b9d7ceef5df95526e5648",
  "@solidjs/signals/dist/prod/store/projection.js": "140b1ede9608ff7d86691b451f1565537e6e35094dcdbda89719af53c6a8f5a8",
  "@solidjs/signals/dist/prod/store/store.js": "12fcd03c111ed38d372c36ec5c8aade5db10b414c370035fcb743c11c6baf604",
  "@solidjs/signals/dist/prod/store/storePath.js": "f192c128b981602139ebfc8c0ec6bdd1e82ba52edfa0fbfb82f38dcafc56e597",
  "@solidjs/signals/dist/prod/store/types.js": "6c7944a5b08f8783d5c4c4c41c07291acf4924c579672fb3814532789c2d91f2",
  "@solidjs/signals/dist/prod/store/utils.js": "2a6446a2eba4e50d312655145f462eb678ea10fc97f9b6c15a7047a4795715a9",
  "@solidjs/web/dist/web.js": "6e125ae3a6b663dcf7ed87c6dad7fb7bed91f2018bf5f87180e663cf20354966",
  "solid-js/dist/internal.js": "8814561b49fc1d19207a74b0a04059da0aea02a731b3dbd5c6dcf9b810cfab2a",
  "solid-js/dist/solid.js": "2a756990d79e59012fb03586c1b5b909b9b64cc87381261f17319670e5149422",
});
export const solidRuntimePrefix = "bench/browser/node_modules/";
export function matchesSolidRuntime(inputs) {
  const runtime = [...inputs].filter(([path]) => path !== "bench/client-heavy/apps/solid.jsx"
    && path !== "bench/client-heavy/apps/input.js");
  return runtime.length === Object.keys(solidRuntimeFiles).length && runtime.every(([path, ref]) =>
    path.startsWith(solidRuntimePrefix) && Object.hasOwn(solidRuntimeFiles, path.slice(solidRuntimePrefix.length))
    && solidRuntimeFiles[path.slice(solidRuntimePrefix.length)] === ref.sha256);
}
export function solidCompilerFiles(target, platform) {
  assert.ok(Object.hasOwn(bindings, target) && target.startsWith(platform + "-"), "unreviewed-solid-compiler-target");
  return { [entry]: entrySha256, [`${compilerPackage}-${target}/compiler.${target}.node`]: bindings[target][1] };
}
export function solidManifestFiles(target) {
  const roots = ["solid-js", "@solidjs/web", "@solidjs/signals", compilerPackage, `${compilerPackage}-${target}`];
  const files = Object.fromEntries(roots.map((name) => {
    const path = `${name}/package.json`;
    assert.ok(Object.hasOwn(manifests, path), "unreviewed-solid-package-manifest");
    return [path, manifests[path]];
  }));
  // The archives have no nested manifests along these module paths. A nearer
  // package.json can override sideEffects without changing any metafile input.
  for (const file of Object.keys(solidRuntimeFiles)) {
    for (let dir = posix.dirname(file); !Object.hasOwn(manifests, `${dir}/package.json`); dir = posix.dirname(dir)) {
      assert.notEqual(dir, ".", "unreviewed-solid-runtime-package");
      files[`${dir}/package.json`] = null;
    }
  }
  return files;
}

export function verifySolidFiles(files, hashFor) {
  for (const [path, expected] of Object.entries(files)) {
    const problem = expected === null ? "unpublished Solid 2 manifest" : "missing or modified Solid 2 input";
    assert.equal(hashFor(path), expected, `${problem} ${path}; run npm --prefix bench/browser ci`);
  }
}

export function solidCompiler(browserPackage) {
  const { platform, arch, env } = process;
  assert.ok(!env.SOLID_COMPILER_NATIVE && !env.NAPI_RS_FORCE_WASI, "Solid compiler overrides are not supported");
  const target = platform + "-" + arch + (platform === "linux" ? "-gnu" : platform === "win32" ? "-msvc" : "");
  const files = solidCompilerFiles(target, platform);
  const modules = join(dirname(browserPackage), "node_modules");
  const fullEntry = join(modules, entry), binding = Object.keys(files)[1], fullBinding = join(modules, binding);
  verifySolidFiles({ ...solidManifestFiles(target), ...files }, (path) => {
    const absolute = join(modules, path);
    return existsSync(absolute) ? createHash("sha256").update(readFileSync(absolute)).digest("hex") : null;
  });
  const require = createRequire(browserPackage), fromCompiler = createRequire(fullEntry);
  assert.equal(require.resolve("@solidjs/compiler"), fullEntry, "Solid compiler escaped bench/browser install");
  assert.equal(fromCompiler.resolve(`@solidjs/compiler-${target}`), fullBinding, "Solid compiler binding escaped bench/browser install");
  for (const local of ["compiler.node", `compiler.${target}.node`])
    assert.ok(!existsSync(join(dirname(fullEntry), local)), "unreviewed local Solid compiler binding");
  // Preload the verified native addon: the public wrapper must not fall back to WASI.
  fromCompiler(fullBinding);
  const { transform } = require(fullEntry);
  return { target, files, transform(source, filename) {
    return transform(source, { filename, generate: "dom", moduleName: "@solidjs/web" }).code;
  } };
}

function directoryId(stat) {
  assert.ok(stat.isDirectory(), "compiler target is not a physical directory");
  return `${stat.dev}:${stat.ino}`;
}

/** Exclusive scratch ownership; a held descriptor prevents inode reuse. */
function reserveCompilerTarget(target) {
  const parent = realpathSync(dirname(target));
  const staging = mkdtempSync(join(parent, ".compiler-owner-")), staged = join(staging, basename(target));
  const currentId = (path = target) => directoryId(lstatSync(path, { bigint: true }));
  const exists = (path) => !!lstatSync(path, { throwIfNoEntry: false });
  let identity, fd;
  try {
    mkdirSync(staged, { mode: 0o700 });
    fd = openSync(staged, constants.O_RDONLY | (constants.O_DIRECTORY ?? 0) | (constants.O_NOFOLLOW ?? 0));
    identity = directoryId(fstatSync(fd, { bigint: true }));
    // Pin before publication. POSIX rename can replace an existing empty
    // directory; mv -n into its fixed parent leaves that name untouched.
    if (process.platform === "win32") {
      assert.ok(!exists(target), "compiler target already exists");
      renameSync(staged, target); // Windows refuses to replace a directory.
    } else {
      try { execFileSync("/bin/mv", ["-n", staged, parent], { stdio: "ignore", timeout: 5000 }); }
      catch (error) {
        // Some mv -n versions exit 1 rather than 0 on a skipped destination.
        if (error.status === 1 && !error.code && !error.signal && exists(staged) && exists(target))
          throw new Error("compiler target already exists", { cause: error });
        throw error;
      }
      assert.ok(!exists(staged), "compiler target already exists");
    }
    assert.equal(currentId(), identity, "compiler target replaced during reservation");
  } catch (error) {
    if (fd !== undefined) closeSync(fd);
    if (exists(staged)) rmdirSync(staged);
    rmdirSync(staging); throw error;
  }
  return {
    async close() {
      try {
        assert.equal(realpathSync(dirname(target)), parent, "compiler target parent changed");
        assert.equal(currentId(), identity, "compiler target replaced before cleanup");
        // Never recursively remove a directory at the public build path. Move
        // it into a private sibling and recheck the pinned inode there first.
        renameSync(target, staged);
        assert.equal(currentId(staged), identity, "compiler target replaced during cleanup");
        await rm(staged, { recursive: true });
      } finally {
        closeSync(fd);
        if (!exists(staged)) rmdirSync(staging);
      }
    },
  };
}

export async function withCompilerTarget(target, build) {
  const owned = reserveCompilerTarget(target);
  try { return await build(); } finally { await owned.close(); }
}

export function compilerSourcePath(root, input, workingDirectory = root) {
  const api = /^[A-Za-z]:\//.test(root) ? win32 : posix;
  const rel = api.relative(root, api.resolve(workingDirectory, input)).replaceAll("\\", "/");
  assert.ok(rel && rel !== ".." && !rel.startsWith("../") && !api.isAbsolute(rel), "escaped-rust-compiler-input");
  return rel;
}

export function compilerWorkingDirectory(metadata) {
  const manifest = metadata.packages.find((p) => p.id === metadata.resolve?.root)?.manifest_path?.replaceAll("\\", "/");
  assert.ok(manifest?.endsWith("/Cargo.toml"), "missing-rust-generator-package");
  return manifest.slice(0, -"/Cargo.toml".length);
}

export function cargoMetadata(stdout) {
  // Cargo writes one JSON object. A Cargo-compatible launcher may surround it
  // with non-JSON queue/status lines.
  const objects = stdout.toString().split(/\r?\n/).filter((line) => line.startsWith("{")).map((line) => JSON.parse(line));
  assert.ok(objects.length === 1 && objects[0].version === 1 && Array.isArray(objects[0].packages), "invalid-cargo-metadata-output");
  return objects[0];
}

// Rust's textual dep-info uses Make escaping, including continuations and spaces.
// Ignore env-dep comments.
export function depInputs(text) {
  const inputs = new Set();
  for (const line of text.replace(/\\\r?\n/g, "").split(/\r?\n/)) {
    if (!line || line.startsWith("#")) continue;
    const colon = line.search(/:\s/);
    assert.ok(colon >= 0 || line.endsWith(":"), "invalid-rust-dep-info");
    if (colon < 0) continue;
    // rustc writes literal Windows separators but escapes spaces in Make paths.
    const rhs = line.slice(colon + 1).replace(/\\(?![\s\\])/g, "/"), words = [];
    let word = "", escaped = false;
    for (const char of rhs) {
      if (escaped) { word += char; escaped = false; }
      else if (char === "\\") escaped = true;
      else if (/\s/.test(char)) { if (word) words.push(word); word = ""; }
      else word += char;
    }
    assert.ok(!escaped, "invalid-rust-dep-info");
    if (word) words.push(word);
    words.forEach((word) => inputs.add(word.replaceAll("$$", "$")));
  }
  return [...inputs].sort();
}

export async function collectCompiler(target, metadata, stdout, root) {
  const meta = cargoMetadata(metadata.stdout);
  const messages = stdout.toString().split(/\r?\n/).filter((line) => line.startsWith("{")).map((line) => JSON.parse(line));
  const artifacts = messages.filter((m) => m.reason === "compiler-artifact");
  const packages = new Map(meta.packages.map((p) => [p.id, p]));
  assert.ok(messages.some((m) => m.reason === "build-finished" && m.success === true), "missing-successful-cargo-build");
  assert.ok(artifacts.some((a) => a.package_id === meta.resolve.root && a.target.name === "client")
    && artifacts.some((a) => packages.get(a.package_id)?.name === "corten-run"), "missing-generator-or-framework-artifact");
  for (const artifact of artifacts) {
    assert.ok(artifact.fresh === false && artifact.filenames.length && packages.get(artifact.package_id)?.targets
      .some((t) => t.name === artifact.target.name && t.src_path === artifact.target.src_path), "unexpected-compiler-artifact");
  }
  const toolchain = JSON.parse(await readFile(join(target, ".rustc_info.json")));
  assert.ok(Number.isInteger(toolchain.rustc_fingerprint) && Object.values(toolchain.outputs).some((v) =>
    v.success && /^rustc \d+\.\d+/m.test(v.stdout) && /\nhost: \S+/.test(v.stdout) && /\nrelease: \S+/.test(v.stdout)), "invalid-rust-toolchain-identity");
  const cwd = compilerWorkingDirectory(meta);
  assert.equal(compilerSourcePath(root.replaceAll("\\", "/"), cwd), "bench/browser/gen", "missing-generator-root");
  const allowed = [resolve(root, "crates"), resolve(cwd), resolve(target, "../vendor"), resolve(target, "release/build")]
    .map((path) => path.replaceAll("\\", "/") + "/");
  const inputs = new Set();
  for (const file of await readdir(join(target, "release"), { recursive: true })) {
    if (!file.endsWith(".d")) continue;
    for (const path of depInputs(await readFile(join(target, "release", file), "utf8"))) {
      const absolute = resolve(cwd, path).replaceAll("\\", "/");
      assert.ok(allowed.some((prefix) => absolute.startsWith(prefix)), "escaped-rust-compiler-input");
      inputs.add(absolute);
    }
  }
  for (const { target: artifact } of artifacts) {
    assert.ok(inputs.has(artifact.src_path.replaceAll("\\", "/")), "missing-artifact-source");
  }
  assert.ok(inputs.has(cwd + "/src/bin/client.rs") && inputs.has(allowed[0] + "corten/src/lib.rs"), "missing-generator-or-corten-inputs");
}
