import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { closeSync, constants, existsSync, fstatSync, lstatSync, mkdirSync, mkdtempSync, openSync, readFileSync, realpathSync, renameSync, rmdirSync } from "node:fs";
import { readdir, readFile, rm } from "node:fs/promises";
import { createRequire } from "node:module";
import { basename, dirname, join, posix, win32, resolve } from "node:path";

export const solidCompilerVersion = "2.0.4";
const compilerPackage = "@solidjs/compiler";
const entry = `${compilerPackage}/index.js`;
const entrySha256 = "5322fd7863ab1e4805583f912b7092d949f5a93ed66bdb974ec803bea9582c7d";
// SHA-256 of package.json extracted from the integrity-verified npm archives.
// esbuild doesn't include these resolution and tree-shaking inputs in its metafile.
const manifests = {
  "solid-js/package.json": "255f32289ee07734f601f84fead577b079e3234961e8e4f3f84ecf7ffb4c84f1",
  "@solidjs/web/package.json": "b203d947b23dff98ac0f398358c774568484854fbcb5647a2e44d5e385360b8b",
  "@solidjs/signals/package.json": "0a8704c3403c7ae87c735eb8d9f5934c23ac11e9bf2b8596810076e5513dc698",
  [`${compilerPackage}/package.json`]: "7cd82571cd19553ef7f31aceb8a9ae3aab893a647481d7a73cd1254a3d1e05fb",
  "@solidjs/compiler-darwin-arm64/package.json": "e686574ce25fedd820045537a54fa21de5c974bee314fea5bd566d9100d719e0",
  "@solidjs/compiler-darwin-x64/package.json": "41e53cda20c79512bf01b0117f0ee1c9517c807e17615876cd2ea1851d4a7e75",
  "@solidjs/compiler-linux-arm64-gnu/package.json": "0792a69bc49420df3b46a6ddc2847a418122a498ef6cab8a61f72e63bbed3f85",
  "@solidjs/compiler-linux-x64-gnu/package.json": "768966fba71f6f11e043fb7748ffc57c3fbc8e829d5b573bac907d3652fe470f",
  "@solidjs/compiler-win32-x64-msvc/package.json": "b8353ba9cb42126044c9f6de07e0ff61bce3baa15f9a3916c6781385767a0d9c",
};
// Archive SRI (base64 SHA-512) and unpacked addon SHA-256.
const bindings = {
  "darwin-arm64": ["RRhqp7t0qA2kVfD9oPDSO/KJzc9H0hdJJbboxOrZj2GHrhrjd2+zCZertHrgikenQPZOX+TnjfF5nquRR1daQw==", "066c9b488c9379b4bd3b8edda91d192a45a0f0f9941e5f37d9aae3b03d03d19a"],
  "darwin-x64": ["8Tc43slX3Nf7QeiXEPFJ3DMcJiQ3K89hVDl7YhHlmscUm3Qp7hKU3kLKOnEL4LyXa7YMnjCl3tZHRyjNWLDRSA==", "b6c1e5086f8b4a44788f54934ab504b88994054be08524c7a71454c98ccb2de3"],
  "linux-arm64-gnu": ["ohCDPDuB/qcrGJ2QI9UfzcGn83HKaAxrOSq/3hrOVMEW/116ppg1xYYBw53U8Xtt9WYWXqDM2NHNp9pxy2aDnA==", "a3395d2fffcaf2c64e9012ac5fb90eb4860c2e974fb43994edc2cec5150f2146"],
  "linux-x64-gnu": ["6YUyQNyhE16znihrhiHOTAf3yncnroasKtpioybbcpJxLQo7FlyVxYhL4ubk7Eabnra/NYLpQVut5Wrdp4GzzA==", "021c4924976a670afdfb00648c1aeb280b91c50d3fc6bf46cbceb79f4d287efe"],
  "win32-x64-msvc": ["DLHeWcECySKAn7MQH2AOMUd4jNlqutiBRkCEKwt14lL+wzxwSnPsGZceA7VcTHapWr6pucouK96O3hifSOwCxw==", "30f124e04347499774a516273ba76d4f1141811a1ed13a263b40a881dba90b44"],
};
export const solidCompilerArchives = Object.freeze(Object.fromEntries(Object.entries(bindings)
  .map(([target, [integrity]]) => {
    // Confirmed against the unpacked manifests: only the GNU bindings have libc.
    const [os, cpu, abi] = target.split("-");
    return [`${compilerPackage}-${target}`, { integrity: `sha512-${integrity}`,
      os: [os], cpu: [cpu], ...(abi === "gnu" ? { libc: ["glibc"] } : {}) }];
  })));
// The dedicated adapter's esbuild production input inventory, hashed from the
// verified npm archives of solid-js, @solidjs/web and @solidjs/signals (2.0.5).
export const solidRuntimeFiles = Object.freeze({
  "@solidjs/signals/dist/prod/affects-marks.js": "53ee0a8dfdd70f42232683f54d6292d87a05e9643e236fc5a69cb6a7af5281df",
  "@solidjs/signals/dist/prod/affects.js": "24f14e4c8627fe82858310fcf788267ca532416bf25bb1bd31524058b475380c",
  "@solidjs/signals/dist/prod/boundaries.js": "dc012ce1d8729f68f890f5285bceb32720375b0e260ea0c55bef20242e47ce8e",
  "@solidjs/signals/dist/prod/core/action.js": "4f8e72e95b119eca28dc2f2b16b43694b584d5960df03f542917f73b5f7142bd",
  "@solidjs/signals/dist/prod/core/async.js": "4098ab800e3b13429e28f12077558d9591ff26c793a5972c84019752d42cd1b7",
  "@solidjs/signals/dist/prod/core/attribution-hooks.js": "4cd5ff261587479501967d9e51edfb3fb975973a581a5905b46ab3d9f0dd1149",
  "@solidjs/signals/dist/prod/core/constants.js": "28424557e81e46511fb5896808bafdc84ff5d7ffa6cd99a37b1082f78fa6af91",
  "@solidjs/signals/dist/prod/core/context.js": "966b4f6f56b294d0f22ed9893f935934600ebd749122e9696b8b01de0279b988",
  "@solidjs/signals/dist/prod/core/copies.js": "4d661dc0a656d3a716f16517187ef920806381dd6fb4644af5835ead8e7a8829",
  "@solidjs/signals/dist/prod/core/core.js": "613c88a054880a1abd9e206a26d148b87c55039a8aff048cb466ee30a1584808",
  "@solidjs/signals/dist/prod/core/dev.js": "0bb6aaaafa1575988b9d35772ba5fd9c21bf19fb86f3c52d4d2b8f533a4d3dc3",
  "@solidjs/signals/dist/prod/core/effect.js": "3baac1eb07be402d5f505a937eb63986c5df2e908a468f7cd62c9f88c9b6d5ab",
  "@solidjs/signals/dist/prod/core/error-hooks.js": "a75d38035570fc4f6e95dcb936f65aae5611e99b8c6b4cb5ae508af850e7b238",
  "@solidjs/signals/dist/prod/core/error.js": "ca7862a93512664562cc5995f3a52b221e66067c7d8b720fac8ff4405b266f44",
  "@solidjs/signals/dist/prod/core/external.js": "9a319ccc828ed81d0b8a85292abeaa6f561297c050612a673d9fb9e958ca985a",
  "@solidjs/signals/dist/prod/core/graph.js": "f9dd770967c7cc76c57a71dc7e9c6dc52e2d4b1d64c75d39b9189147d1c7c890",
  "@solidjs/signals/dist/prod/core/guesses.js": "f3b384d9336f309f083f7cb117bf264a8fc042594aca9ea44954f802a1a71fd4",
  "@solidjs/signals/dist/prod/core/heap.js": "bd58398eafa5ec737bbf0abe46ade55c8aec7b0af8c34e44999bb6411070d628",
  "@solidjs/signals/dist/prod/core/identities.js": "9aa009af39ebcb038203bf37b55235a84f3160eb1312c04501c45ec161eae7b6",
  "@solidjs/signals/dist/prod/core/invariants.js": "7bdaa332c1eee52cd5c8a7f3f7f9e19bfcb99673af176ed38923adc6c85c53dd",
  "@solidjs/signals/dist/prod/core/lanes.js": "0f93eab81ec95a2a601f5ba50aadd5bc017a2d9fd4ca1803dd3bd9ff5cc4d3b1",
  "@solidjs/signals/dist/prod/core/owner.js": "66b190f2137f1dd357f36f2382ec4408793e225fb294149047d705c045a5398f",
  "@solidjs/signals/dist/prod/core/scheduler.js": "cf2a9725d9ad9f639e0a458bc3732cb5c7ffb186aec4c1e51514680b2158d1ba",
  "@solidjs/signals/dist/prod/core/truth.js": "85ec33a67a271a355cf035a74ffa59992be0d0a8b7ed8840a50db3bf26cee044",
  "@solidjs/signals/dist/prod/core/verdict.js": "3b9c0ab053477361b4129279abd40628c241ee6e75dc84215dbbb393a16a36f7",
  "@solidjs/signals/dist/prod/deferred.js": "ac38cee247f50d85372d674f2dd52370f0a4b5d5a25962022bdb36225419c67f",
  "@solidjs/signals/dist/prod/flatten.js": "906a0a68ebb9fe3dac2275fe150e65d24bf6f8b8a08442652a1589626cf7b5fc",
  "@solidjs/signals/dist/prod/from.js": "7f5e51e3f89f325aae8dbce5951cb3f53e0436635e88fa97e6d010a6807320c2",
  "@solidjs/signals/dist/prod/index.js": "aa0e6541e1491099332abc0f23a7ae117aeef49c714c6609fdce8151208390cf",
  "@solidjs/signals/dist/prod/map.js": "08c40dd1d3a6b8599d78b6d26b86d2d6afc49221449e87b91f0eb6347bb4c73d",
  "@solidjs/signals/dist/prod/reveal.js": "856d6ed338de4470624a42f86779fafef9dacc2229cfcafd479514aa6f09cea4",
  "@solidjs/signals/dist/prod/signals.js": "dd9098278eccb208620d83962df8723616608b5fd58f5777224d4fc067eef1c1",
  "@solidjs/signals/dist/prod/store/affects.js": "8bfe9d8e4500bf33e9d5b009ff8b15013325dc87c9174f2a8a318984b1a27dd3",
  "@solidjs/signals/dist/prod/store/edges.js": "c6d3b02e483e1aad8c5e3c7658ce0ca2d7e4183bb8e9cfd48bf9ea520fffb3a4",
  "@solidjs/signals/dist/prod/store/hooks.js": "1fcf26de1066cc72c9760350ec6d86ea447e58c117d3a414d8b0648fb8e8e7a1",
  "@solidjs/signals/dist/prod/store/index.js": "b305466d1f788517f884f236909596bed0aa9531e2ee4d39f431787a43d0286c",
  "@solidjs/signals/dist/prod/store/storePath.js": "f192c128b981602139ebfc8c0ec6bdd1e82ba52edfa0fbfb82f38dcafc56e597",
  "@solidjs/signals/dist/prod/store/thin.js": "7069d9ca3a2158f2f30184905da46fb4c9e2e71f47c1f0b4ae6ee08163c34a67",
  "@solidjs/signals/dist/prod/store/thinList.js": "2a8f08a7fd0232b5aa3cd4a4d61723393f09c7e15a84557530d83f3b10e7e91e",
  "@solidjs/signals/dist/prod/store/thinOptimistic.js": "f6ccbc9c38a6a69f57fc3a63123e922296dcc85235d251ec52458ece612eb80f",
  "@solidjs/signals/dist/prod/store/thinParents.js": "622d88e78fcf354d5fc565d818d16641e30b6c57fbd08387315b8bf1e5191f90",
  "@solidjs/signals/dist/prod/store/thinProjection.js": "d66532e64c4d50263ee6842de138f5b1658e9224e2cacc32383e18da96ddd5e3",
  "@solidjs/signals/dist/prod/store/types.js": "5dddfb98a3f2d0e972f451267aab22967fb8c11eea8b94ff067e1854a7d5e7bf",
  "@solidjs/signals/dist/prod/store/utils.js": "7f4f8e960d68bb5249aeb42294f77303f27ea2c7e41621378c38763f1542db2d",
  "@solidjs/web/dist/web.js": "d2350e594389fa78eb7670b969bc2894509e0b9c4c847935bac82710d85043d3",
  "solid-js/dist/internal.js": "8814561b49fc1d19207a74b0a04059da0aea02a731b3dbd5c6dcf9b810cfab2a",
  "solid-js/dist/solid.js": "7a4f63d0b6f73bba8d1fe30297b5609804dea64d26842b719cdf5840246c72f3",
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
