import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { closeSync, constants, existsSync, fstatSync, lstatSync, mkdirSync, mkdtempSync, openSync, readFileSync, readdirSync, realpathSync, renameSync, rmdirSync } from "node:fs";
import { readdir, readFile, rm } from "node:fs/promises";
import { createRequire } from "node:module";
import { basename, dirname, join, relative, resolve, sep, isAbsolute, posix, win32 } from "node:path";

export const solidCompilerVersion = "2.0.3";
const compilerPackage = "@solidjs/compiler";
const entry = `${compilerPackage}/index.js`;
const entrySha256 = "5322fd7863ab1e4805583f912b7092d949f5a93ed66bdb974ec803bea9582c7d";
// SHA-256 of package.json extracted from the integrity-verified npm archives.
// esbuild doesn't include these resolution and tree-shaking inputs in its metafile.
const manifests = {
  "solid-js/package.json": "07322c41573bcb1284dabcd063e1e8a5852f3fa4cd6be37ba0ae33431dc48043",
  "@solidjs/web/package.json": "dbd73a5d935214d0e110e0e2fe7bb81d0eb8bdbbcd672bdf152c5077088e42fe",
  "@solidjs/signals/package.json": "d0042fa8254b392d4625633f589fda3dd003609e04f6c18de597f857d9037c71",
  [`${compilerPackage}/package.json`]: "801af0e3923f368ea20709c16a5a5af4974c81e347b1eca5222a8dfd04083423",
  "@solidjs/compiler-darwin-arm64/package.json": "4782dc506b8232fe62afd56d50aa9d44faae38d993dc4f807da9e453245c0f69",
  "@solidjs/compiler-darwin-x64/package.json": "0f29ca13d108fe414309f4f0d50d2c1d84c58b7f1965b9857aafae23fed6b095",
  "@solidjs/compiler-linux-arm64-gnu/package.json": "5f550707ba9cf44015f40b4ed7e27c94d6d51c3fd4848332bca12784d273610f",
  "@solidjs/compiler-linux-x64-gnu/package.json": "2cd9a7603fdd253b02d342e63bbe4f340256bea0d658cb81246ea9f12bd7af19",
  "@solidjs/compiler-win32-x64-msvc/package.json": "4df9440e348f63991525f8ba01bf165c739a9aafe4323bad02c1fef360da9bab",
};
// Archive SRI (base64 SHA-512) and unpacked addon SHA-256.
const bindings = {
  "darwin-arm64": ["X0HUNmnrQDayNdnJeXpu96qtHqyHMFAFyOkXN9U4DCc0s+Mx6W30RvyPK7TedMao05osAdr/wWg5ycICxFdRww==", "819b70d607305cb53f88b9b2bf6d377465b40875dfcca8fa5900dd21030de8d0"],
  "darwin-x64": ["N0bySpSsxB4xwF66yqJwnPCzCqnxaorkyucJqFtgl6u3Wi8cYcmUFW9+6CyDm5YLVQBBDnl622KS4t51LD8yNw==", "18bb62137c603e1f52d951cced2e0dd584548fe0590a3bb5593c5e4031c90964"],
  "linux-arm64-gnu": ["ZxXB/qtHDYlucbBfLRvjGXFjAv1dLs/3PvA0IgU2IjcF0YmBjzHvYp25o7UFi07HLrAsSRZXasND7R2VKMcBLw==", "63e08c64c47b39df4f7291c55ef412e3f8655648b3d6f93ac2e17c1338643acf"],
  "linux-x64-gnu": ["xcJp6ApQu30uC+74lj8beulmaZsVo7kXjI+rPgH6SXhRcv74XXa7yvbAyO0v+66+dPXuUT6ztxy5q9zHrfMx+g==", "61a3598cbdc5f50f4028f703970302c7e611b8cfc1f53de3c13b76801219afc3"],
  "win32-x64-msvc": ["nRY5PkGieRnyUH1HASIq3V0YSzfozLQS5U3rSglSqS1a/MY/gAyvPBN2MOtqXBM+QtcOBwHoTLvI0Tx69uzmCQ==", "8a1fa6e637c8492a01b7d4d59918585c40f084aded17b391d9000984d55070c2"],
};
export const solidCompilerArchives = Object.freeze(Object.fromEntries(Object.entries(bindings)
  .map(([target, [integrity]]) => {
    // Confirmed against the unpacked manifests: only the GNU bindings have libc.
    const [os, cpu, abi] = target.split("-");
    return [`${compilerPackage}-${target}`, { integrity: `sha512-${integrity}`,
      os: [os], cpu: [cpu], ...(abi === "gnu" ? { libc: ["glibc"] } : {}) }];
  })));
// The dedicated adapter's esbuild production input inventory, hashed from the
// verified npm archives of solid-js, @solidjs/web and @solidjs/signals (2.0.4).
export const solidRuntimeFiles = Object.freeze({
  "@solidjs/signals/dist/prod/affects-marks.js": "4ee8c0b65924fc6dd763604cb9a3d605cd29209a44872c18254251975802cf77",
  "@solidjs/signals/dist/prod/affects.js": "f09b02cebab84af0639bc0dc9764b1e1a9a488f7aeae5feb81c70e0a40324808",
  "@solidjs/signals/dist/prod/boundaries.js": "666db709edf8c965a3e94ea89279ed3184a93d2296a624c5a8fcc5cac7a33758",
  "@solidjs/signals/dist/prod/core/action.js": "4f8e72e95b119eca28dc2f2b16b43694b584d5960df03f542917f73b5f7142bd",
  "@solidjs/signals/dist/prod/core/async.js": "4098ab800e3b13429e28f12077558d9591ff26c793a5972c84019752d42cd1b7",
  "@solidjs/signals/dist/prod/core/attribution-hooks.js": "4cd5ff261587479501967d9e51edfb3fb975973a581a5905b46ab3d9f0dd1149",
  "@solidjs/signals/dist/prod/core/constants.js": "28424557e81e46511fb5896808bafdc84ff5d7ffa6cd99a37b1082f78fa6af91",
  "@solidjs/signals/dist/prod/core/context.js": "966b4f6f56b294d0f22ed9893f935934600ebd749122e9696b8b01de0279b988",
  "@solidjs/signals/dist/prod/core/copies.js": "4d661dc0a656d3a716f16517187ef920806381dd6fb4644af5835ead8e7a8829",
  "@solidjs/signals/dist/prod/core/core.js": "c56783f673538a23a39a1018f6ba3c7b4ded33ae34fe5f132ec29e8646475436",
  "@solidjs/signals/dist/prod/core/dev.js": "0bb6aaaafa1575988b9d35772ba5fd9c21bf19fb86f3c52d4d2b8f533a4d3dc3",
  "@solidjs/signals/dist/prod/core/effect.js": "10c0e9f19da94ad10ec9cc1f21a60150a3b56e8e92969f7561776a8d3e409456",
  "@solidjs/signals/dist/prod/core/error-hooks.js": "a75d38035570fc4f6e95dcb936f65aae5611e99b8c6b4cb5ae508af850e7b238",
  "@solidjs/signals/dist/prod/core/error.js": "ca7862a93512664562cc5995f3a52b221e66067c7d8b720fac8ff4405b266f44",
  "@solidjs/signals/dist/prod/core/external.js": "9a319ccc828ed81d0b8a85292abeaa6f561297c050612a673d9fb9e958ca985a",
  "@solidjs/signals/dist/prod/core/graph.js": "f9dd770967c7cc76c57a71dc7e9c6dc52e2d4b1d64c75d39b9189147d1c7c890",
  "@solidjs/signals/dist/prod/core/guesses.js": "3992bb027b192f420f0d9588c06dcf8d0894835646dd1da68f01072750eb72ea",
  "@solidjs/signals/dist/prod/core/heap.js": "bd58398eafa5ec737bbf0abe46ade55c8aec7b0af8c34e44999bb6411070d628",
  "@solidjs/signals/dist/prod/core/identities.js": "9aa009af39ebcb038203bf37b55235a84f3160eb1312c04501c45ec161eae7b6",
  "@solidjs/signals/dist/prod/core/invariants.js": "7bdaa332c1eee52cd5c8a7f3f7f9e19bfcb99673af176ed38923adc6c85c53dd",
  "@solidjs/signals/dist/prod/core/lanes.js": "a21c7513bef76111b5b8a48bd0237b38bb8d74d2556ebafebcafa163cfae96fc",
  "@solidjs/signals/dist/prod/core/owner.js": "472ee9da117fa936a62d644ad11c447b83c3a1d815522f7351db46ff095bbdf1",
  "@solidjs/signals/dist/prod/core/scheduler.js": "d9ff5ace7ddfd90273fcdcb80fbf28d821422aa7cadf296dd4c23580d9d48bc0",
  "@solidjs/signals/dist/prod/core/truth.js": "587c8ef71e2834cd36b02af60aa94a9f112f83c9bdf94413e5f2b9fb3b564ce2",
  "@solidjs/signals/dist/prod/core/verdict.js": "e33ab6cf204e6a2721a9eb97820cae2db9c71516fb836f5628423b0668f3b152",
  "@solidjs/signals/dist/prod/deferred.js": "7b1ea9a70e232121b48576697a44d3559d0160f118347ce5a64f1c36d303f363",
  "@solidjs/signals/dist/prod/flatten.js": "906a0a68ebb9fe3dac2275fe150e65d24bf6f8b8a08442652a1589626cf7b5fc",
  "@solidjs/signals/dist/prod/from.js": "7f5e51e3f89f325aae8dbce5951cb3f53e0436635e88fa97e6d010a6807320c2",
  "@solidjs/signals/dist/prod/index.js": "71fabd6fde4b6d0cbdbb270f8404d02275c78eb84ee1f25e847d10255526eaa3",
  "@solidjs/signals/dist/prod/map.js": "9a8906375904a8aa0d5dfaf84e56b12a6e0bbb39582b2644bf1dafebc8759ca4",
  "@solidjs/signals/dist/prod/reveal.js": "25877cb8397de93c3ce3302db7cd44bc572970529c8eb2549e6f1ba9144786f1",
  "@solidjs/signals/dist/prod/signals.js": "048863b271246a0179eb485960936eb7b2e8eb4e0a30ada2b4f3490732f550f6",
  "@solidjs/signals/dist/prod/store/affects.js": "59d3b03ebc0a27eaf92c2895a37e233d93e36f18695ddc07aa62f79e859f2e24",
  "@solidjs/signals/dist/prod/store/edges.js": "2e7631292bc1202b228d59eeab72b6dd70db8b5e5ad87cc4f6027df0a2251abe",
  "@solidjs/signals/dist/prod/store/hooks.js": "f3785a1bb572aaa574a5b2d5da3af693a4ad2c7fde311e62d8f723861c2fd029",
  "@solidjs/signals/dist/prod/store/index.js": "105a8f1fb83853560f5f5d171f437faa49c7f671fcaea37715ea15d2a5bb8754",
  "@solidjs/signals/dist/prod/store/optimistic.js": "8d1f71339c3b97ba06e2640568d28a300177b261c9f1214555c8d9b3348b16ed",
  "@solidjs/signals/dist/prod/store/projection.js": "2666d3fddc9c6f546e5126aee8b9b6c7000d9701ce8127c88a19d7bdfe49dc1f",
  "@solidjs/signals/dist/prod/store/reconcile.js": "e284cb32385a6381a2736fc7286a8460c895f61fd7ab7851b422f3737f6272b6",
  "@solidjs/signals/dist/prod/store/store.js": "fcc5af7153eb09008a60a29e3b10de0ec607d4b1f8eeee29c66e60b6affd31d1",
  "@solidjs/signals/dist/prod/store/storePath.js": "f192c128b981602139ebfc8c0ec6bdd1e82ba52edfa0fbfb82f38dcafc56e597",
  "@solidjs/signals/dist/prod/store/target.js": "a23d05e3864bb954044abc343293e981b984c6fe8f5e19e1f97314a196737c3f",
  "@solidjs/signals/dist/prod/store/types.js": "5dd4904e3768ecb88ec38e0be19fc1fddaa3cee10c2f26b7f1f96d05e2c00cf2",
  "@solidjs/signals/dist/prod/store/utils.js": "555ff19a2909c3f36b14d1d3e13eb9564c572db0a825571ed3ab688d115fb477",
  "@solidjs/web/dist/web.js": "e5b318e3ee019e47007325c591bb76dfc14a7fc113abfabf6f495451e05dac07",
  "solid-js/dist/internal.js": "8814561b49fc1d19207a74b0a04059da0aea02a731b3dbd5c6dcf9b810cfab2a",
  "solid-js/dist/solid.js": "6549943116e7230b0d145da1e5ef9646d9c0d11f94e954f773f6c1dceff44deb",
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

const compilerTargetId = "CORTEN_ISOLATED_COMPILER_TARGET_ID";
function directoryId(stat) {
  assert.ok(stat.isDirectory(), "compiler target is not a physical directory");
  return `${stat.dev}:${stat.ino}`;
}

/** Exclusive scratch ownership; a held descriptor prevents inode reuse. */
export function reserveCompilerTarget(target) {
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
    env: { [compilerTargetId]: identity },
    async close(remove) {
      try {
        if (remove) {
          assert.equal(realpathSync(dirname(target)), parent, "compiler target parent changed");
          assert.equal(currentId(), identity, "compiler target replaced before cleanup");
          // Never recursively remove a directory at the public build path. Move
          // it into a private sibling and recheck the pinned inode there first.
          renameSync(target, staged);
          assert.equal(currentId(staged), identity, "compiler target replaced during cleanup");
          await rm(staged, { recursive: true });
        }
      } finally {
        closeSync(fd);
        if (!exists(staged)) rmdirSync(staging);
      }
    },
  };
}

export async function withCompilerTarget(target, build) {
  const delegated = process.env[compilerTargetId];
  if (delegated !== undefined) {
    assert.equal(directoryId(lstatSync(target, { bigint: true })), delegated, "compiler target differs from campaign reservation");
    assert.equal(readdirSync(target).length, 0, "campaign compiler target is not fresh");
    return build();
  }
  const owned = reserveCompilerTarget(target);
  try { return await build(); } finally { await owned.close(true); }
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
  // with non-JSON queue/status lines; keep all raw bytes in the tool receipt.
  const objects = stdout.toString().split(/\r?\n/).filter((line) => line.startsWith("{")).map((line) => JSON.parse(line));
  assert.ok(objects.length === 1 && objects[0].version === 1 && Array.isArray(objects[0].packages), "invalid-cargo-metadata-output");
  return objects[0];
}

// Rust's textual dep-info uses Make escaping, including continuations and spaces.
// Retain the original bytes too; env-dep comments are observations, not commands.
export function depInputs(text) {
  const inputs = new Set();
  for (const line of text.replace(/\\\r?\n/g, "").split(/\r?\n/)) {
    if (!line || line.startsWith("#")) continue;
    const colon = line.search(/:\s/);
    assert.ok(colon >= 0 || line.endsWith(":"), "invalid-rust-dep-info");
    if (colon < 0) continue;
    const rhs = line.slice(colon + 1), words = [];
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

export async function collectCompiler(evidence, target, metadata, stdout) {
  const value = { schema: "client-heavy-compiler-inputs/v1", metadata, toolchain: null, artifacts: [], depfiles: [], inputs: [], unavailable: [] };
  try {
    value.toolchain = await evidence.blob(await readFile(join(target, ".rustc_info.json")));
    const meta = cargoMetadata(metadata.stdout), messages = stdout.toString().split(/\r?\n/).filter((line) => line.startsWith("{"))
      .map((line) => JSON.parse(line));
    value.artifacts = messages.filter((m) => m.reason === "compiler-artifact");
    assert.ok(value.artifacts.length > 0, "missing-rust-compiler-artifacts");
    const manifest = meta.packages.find((p) => p.name === "corten-run")?.manifest_path.replaceAll("\\", "/");
    assert.ok(manifest?.endsWith("/crates/corten/Cargo.toml"), "missing-rust-source-root");
    const compilerRoot = manifest.slice(0, -"/crates/corten/Cargo.toml".length);
    value.compilerRoot = compilerRoot;
    const paths = new Set();
    let count = 0;
    const walk = async (directory) => {
      for (const entry of await readdir(directory, { withFileTypes: true })) {
        assert.ok(++count <= 40000 && !entry.isSymbolicLink(), "compiler-tree-limit-or-link");
        const file = join(directory, entry.name);
        if (entry.isDirectory()) await walk(file);
        else if (entry.name.endsWith(".d")) {
          const bytes = await readFile(file), inputs = depInputs(bytes.toString());
          value.depfiles.push({ path: relative(target, file).replaceAll("\\", "/"), ...await evidence.blob(bytes), inputs });
          inputs.forEach((path) => paths.add(path));
        }
      }
    };
    await walk(target);
    assert.ok(value.depfiles.length > 0, "missing-rust-dep-info");
    for (const path of [...paths].sort()) {
      const normalized = path.replaceAll("\\", "/");
      const sourcePath = compilerSourcePath(compilerRoot, normalized, compilerWorkingDirectory(meta));
      const local = resolve(evidence.root, sourcePath), rel = relative(evidence.root, local);
      assert.ok(!isAbsolute(rel) && rel !== ".." && !rel.startsWith(`..${sep}`), "escaped-rust-compiler-input");
      value.inputs.push({ path, sourcePath, ...await evidence.file(evidence.root, rel) });
    }
  } catch (error) { value.unavailable.push({ name: error.name }); evidence.blockers.push("compiler-input-closure-incomplete"); }
  // stdout is retained in cargo-run.json, metadata's actual bytes in cargo-metadata.json.
  value.metadata = "evidence/cargo-metadata.json";
  await evidence.save("evidence/compiler-inputs.json", value);
  return value;
}
