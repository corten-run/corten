import { createHash } from "node:crypto";
import { groupNames, selectedApps } from "./registry.mjs";
import { candidateDependencies } from "../client-heavy/contract.mjs";
import { solidCompilerArchives, solidCompilerVersion } from "../client-heavy/compiler.mjs";
import { posix } from "node:path";
// Resolve only the declared root tooling package, never an ancestor/global or
// the benchmark's unrelated transitive parser. Immutable replay must capture it too.
import semver from "../../node_modules/semver/index.js";

export const latestStableSchema = "benchmark-latest-stable-evaluation/v1";
export const candidateLatestStableSchema = "benchmark-latest-stable-evaluation/v2";
export const latestStableSources = Object.freeze({
  policy: "bench/workloads/latest-stable.json",
  manifest: "bench/browser/package.json",
  lockfile: "bench/browser/package-lock.json",
  toolingManifest: "package.json",
  toolingLockfile: "package-lock.json",
});
export const policyParser = Object.freeze({ package: "semver", version: "7.8.6",
  integrity: "sha512-9lpSSU4Mly3mrtruwLs1eLK6+gzbzqeBFwRNjIjE+9LuDpWdYctrQlQ3ej1Ilgi7gknpsTRnPoLP8DpCHqHIJw==" });

// A policy edit, including removal of a blocker, needs a reviewed evaluator update.
// This is an integrity check on the fixed record, not a signature or a latest resolver.
const reviewedPolicySha256 = "091ec3f9d888cd2474debff2f08dbb41596d641f6c547d5d91eb7966cfff5580";
const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
const canonical = (value) => value && typeof value === "object"
  ? Array.isArray(value) ? `[${value.map(canonical).join(",")}]`
    : `{${Object.keys(value).sort().map((key) => `${JSON.stringify(key)}:${canonical(value[key])}`).join(",")}}`
  : JSON.stringify(value);
const dependencyKinds = ["dependencies", "optionalDependencies", "peerDependencies", "peerDependenciesMeta"];

// Reviewed primary-registry observation supplied on 2026-12-14 UTC. These facts
// cannot be advanced by editing a policy date, a lock or an authored verdict.
// New observations require source review; this is not a network latest resolver.
const observedAt = "2026-12-14T15:22:07.376Z";
const reviewedSolid2 = Object.freeze({
  metadata: "7741e372f237f67b81a7174ec4ab879f5053a41a6159c0eaa046d573294b08d8",
  observedAt: "2026-12-14T15:22:07.358Z",
  version: solidCompilerVersion,
});
const solid2Roots = Object.freeze(["@solidjs/compiler", "@solidjs/web", "esbuild", "solid-js"]);
// Transitive executable runtime of the Solid 2 adapter, not a new latest target.
const solidSignals = {
  version: "2.0.5",
  resolved: "https://registry.npmjs.org/@solidjs/signals/-/signals-2.0.5.tgz",
  integrity: "sha512-oiqlo1pQYs6YjXqmdHv7Iw8K8LPUeez0JHrLCViZg7JfPGyF+0yTjPLoI9tsW6GIla6dPwFuVX+1ChSWpuGugQ==",
};
// Exact primary response identities, not eligible verdicts. Below we also parse
// their bytes and recompute targets, dependency paths and native-consumer scope.
const reviewedRegistry = Object.freeze({
  "@babel/core": ["8.1.7", "5e108a5f10b62ffd36ac9c6892fbb18d530644e48dc3225de456962d83484077"],
  "babel-preset-solid": ["1.9.19", "5607d3867fc265be88881506bd28b15e8ab14a961b5c9dabfcce3556684f8068"],
  "esbuild": ["0.28.2", "7a6838097b106ef5d8877fd543a1e25c46e5eb1730945fb7e57bc467c12c7c8c"],
  "react": ["19.3.1", "ecf8c02b9096a7813842d87fae50a707a8809c5c3d0ec6b359ac51d40188ff6f"],
  "react-dom": ["19.3.1", "2d72d7d33a8b0fea5614e1b415d06470877efa8eebbdf638cee04e5b83c2c7a5"],
  "remix": ["3.4.0", "780d6858ff8b09575c82c95e79c5a7d82c2d1cee4f4dbeed97e9f95cfe039075"],
  "solid-js": ["2.0.5", "161043dd62a01d68d4648b20da3f20ec73956ccb83edf708c525e47d9a743e5d"],
  // Svelte alone was rechecked after the batch above. Bind its exact response time.
  "svelte": ["5.61.1", "6d2f4e1337d78f6baa93a5754f5d9c4763c9bd99d2432738bde7b218bdbd0f8b", "2026-12-16T14:19:37.986Z"],
  "vue": ["3.5.47", "0406e8424a13508ada65f8fddda83eec9291f2026120aec46c8cc726d5f22990"],
  "@vue/compiler-sfc": ["3.5.47", "9f7f171771a7393e2ad5f8a22df12bb3eb826ff5ba21cf2aff96dae27358686b"],
  "@babel/parser": ["8.1.7", "f28d0d823c1f6a05e99b9adebb0ac89bdc22822382d59f1abb00031b99795cca"],
  "babel-plugin-jsx-dom-expressions": ["0.40.14", "5b401b6520332ddd9fac5dc2d285e31d8bffa6d14b2c6e02dbf81e5174ce3ed5"],
  "@solidjs/web": ["2.0.5", "75678fc504965724c4fd53d210f4882fa1b867aa800c8b4b4efa99bf2af9176c"],
  "@remix-run/test": ["1.2.1", "8fde009da5fa564ed6dce0fa21b54d4f5249059c5a27b3079a4545778daf04bf"],
});
// Reviewed version response at https://registry.npmjs.org/esbuild/0.27.2.
// Bind both the archive and its published dependency maps (including binaries).
const privateEsbuild = Object.freeze({
  version: "0.27.2", resolved: "https://registry.npmjs.org/esbuild/-/esbuild-0.27.2.tgz",
  integrity: "sha512-HyNQImnsOC7X9PMNaCIeAm4ISCQXs5a5YasTXVliKv4uuBo1dKrG0A+uQS8M5eXjVMnLg3WgXaKvprHlFJQffw==",
  dependencySha256: "6ddacbd6815df6ddbaff1acb08c11e0533693e7aa81735a18b1f40a679cce1af",
});
// Preserve the reviewed 5.61.0 archive and dependency maps while the observed
// Svelte release is less than three days old.
const heldSvelte = Object.freeze({
  version: "5.61.0", resolved: "https://registry.npmjs.org/svelte/-/svelte-5.61.0.tgz",
  integrity: "sha512-XRrFBqxmxrG3E/XYjxjq0fplc+fjIS//mR6+3jJqybxWoClOMQ+zmByv/j1nY5oLwLfTvZCzBjbMCDLq5wdNUA==",
  dependencySha256: "ae8b83b97149c0af9fef200a89eef3a09c6d5f17d34efd6581a0377fa76719da",
});
// From the prior reviewed registry responses. These locks do not follow the
// latest observation while the Remix repeat-mount regression is open.
const heldRemix = Object.freeze({
  version: "3.3.0", resolved: "https://registry.npmjs.org/remix/-/remix-3.3.0.tgz",
  integrity: "sha512-k5HSwHSp5c62zgSTGqvirluoOSZb/gW3Kwb22n11pK6P8b8IbzrU2dqEhzMkFg81SxPThUhTP9MwOc20N1tZVQ==",
  dependencySha256: "ab7633b4a6d5cd8b882070d4d4b70c1eeb95a2c8bf07eb5e685d9c2d7ea0e3d4",
});
const heldRemixTest = Object.freeze({
  version: "1.2.0", resolved: "https://registry.npmjs.org/@remix-run/test/-/test-1.2.0.tgz",
  integrity: "sha512-OLJYYHmJw8MYCutVNNUyHgYaAzyjaKdmEOXrL4GfZzxSoBHwr7q5xot5hU+z/l91P6YqV/H4Yo6hDN+1WROQwA==",
  dependencySha256: "fb161d7ce9ca2d933d3a3834541300d41cc858c868f6889ad83472de51531813",
});
const heldPackages = new Map([["svelte", heldSvelte], ["remix", heldRemix], ["@remix-run/test", heldRemixTest]]);
export const registryObservationSchema = "benchmark-npm-registry-observation/v1";
export const unsupportedSolidReason = "latest-stable-solid-2-needs-compatible-stable-compiler";

/**
 * Offline, read-only policy evaluation of UTF-8 source strings or byte arrays.
 * The caller must bind these exact bytes AND this module/registry to its trusted
 * source closure, then recompute on offline admission, not trust a saved verdict.
 * Lock metadata is not proof of installed compiler bytes; retain npm closure checks.
 * A valid result describes pinned inputs, never that a group or journey is eligible.
 * Keep every campaign/group/contender and its native outcomes visible. This module
 * does not launch, filter or mutate them, nor decide global campaign admission.
 * Not-applicable means only that this fixed client policy does not cover the group.
 */
export function evaluateLatestStable(input = {}) {
  const result = { schema: candidateLatestStableSchema, group: typeof input?.group === "string" ? input.group : null,
    valid: false, status: "invalid", groupComparisonEligible: false, checkedOn: null,
    errors: [], targets: [], sources: {}, candidates: [] };
  const read = (name) => {
    const source = input?.[name];
    if (typeof source !== "string" && !(source instanceof Uint8Array)) throw new Error(`${name}:missing-source`);
    const bytes = Buffer.from(source);
    result.sources[name] = { path: latestStableSources[name], bytes: bytes.length, sha256: sha256(bytes) };
    try { return JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(bytes)); }
    catch { throw new Error(`${name}:invalid-json`); }
  };
  const need = (condition, reason) => { if (!condition) throw new Error(reason); };
  try {
    const record = read("policy");
    need(record?.schema === "benchmark-latest-stable-policy/v2", "policy:unreviewed-schema");
    need(canonical(Object.keys(record).sort()) === canonical(["schema", "checkedOn", "observedAt", "observations", "candidates", "unsupported", "legacy", "solid2"].sort()), "policy:unexpected-fields");
    need(record.checkedOn === observedAt.slice(0, 10) && record.observedAt === observedAt, "policy:unreviewed-observation-date");
    const registry = record.observations;
    need(registry?.schema === registryObservationSchema && registry.observedAt === observedAt
      && canonical(Object.keys(registry).sort()) === canonical(["schema", "observedAt", "packages"].sort())
      && canonical(Object.keys(registry.packages).sort()) === canonical(Object.keys(reviewedRegistry).sort()), "policy:unreviewed-observations");
    const observations = {};
    for (const [name, [version, identity, recheckedAt]] of Object.entries(reviewedRegistry)) {
      const response = registry.packages[name];
      need(response && canonical(Object.keys(response).sort()) === canonical(["url", "observedAt", "status", "bytes", "sha256", "raw"].sort()), "policy:invalid-registry-response");
      const bytes = Buffer.from(response.raw ?? "");
      need(response.status === 200 && response.url === `https://registry.npmjs.org/${encodeURIComponent(name)}/latest`
        && (recheckedAt ? response.observedAt === recheckedAt
          : typeof response.observedAt === "string" && Number.isFinite(Date.parse(response.observedAt)) && Date.parse(response.observedAt) <= Date.parse(observedAt)
            && Date.parse(response.observedAt) >= Date.parse(observedAt) - 2000)
        && response.bytes === bytes.length && response.sha256 === identity && sha256(bytes) === identity, "policy:registry-response-identity-mismatch");
      const metadata = JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(bytes));
      need(metadata.name === name && metadata.version === version && /^\d+\.\d+\.\d+$/.test(metadata.version), "policy:registry-version-mismatch");
      observations[name] = metadata;
    }
    const roots = { ...candidateDependencies, solid: solid2Roots };
    need(canonical(record.candidates) === canonical(roots), "policy:candidate-membership-mismatch");
    need(record.unsupported === null, "policy:unreviewed-unsupported-disposition");
    const compiler = "@solidjs/compiler", response = record.solid2;
    const bytes = Buffer.from(response?.raw ?? "");
    need(response && canonical(Object.keys(response).sort()) === canonical(["url", "observedAt", "status", "bytes", "sha256", "raw"].sort())
      && response.observedAt === reviewedSolid2.observedAt
      && response.url === "https://registry.npmjs.org/%40solidjs%2Fcompiler/latest" && response.status === 200
      && response.bytes === bytes.length && response.sha256 === reviewedSolid2.metadata && sha256(bytes) === reviewedSolid2.metadata,
    "policy:unreviewed-solid-compiler");
    const metadata = JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(bytes));
    need(metadata.name === compiler && metadata.version === reviewedSolid2.version, "policy:unreviewed-solid-compiler");
    if (input.group === "client-heavy") observations[compiler] = metadata;
    need(sha256(canonical(record.legacy)) === reviewedPolicySha256, "policy:changed-legacy-record");
    need(groupNames.includes(input.group), "group:unknown");
    result.checkedOn = record.checkedOn;
    result.observation = { observedAt, packages: Object.fromEntries(Object.entries(observations).map(([name, value]) =>
      [name, { version: value.version, peers: value.peerDependencies ?? {}, // Each response's own validated time: a recheck's bound time, else within the batch's two seconds.
        observedAt: (registry.packages[name] ?? record.solid2).observedAt,
        source: (registry.packages[name] ?? record.solid2).url, sha256: (registry.packages[name] ?? record.solid2).sha256 }])) };
    if (input.group !== "client-heavy") return { ...result, schema: latestStableSchema, valid: true, status: "not-applicable", groupComparisonEligible: null };
    const manifest = read("manifest"), lock = read("lockfile"), tooling = read("toolingManifest"), toolingLock = read("toolingLockfile");
    need(tooling?.devDependencies?.semver === policyParser.version && !Object.hasOwn(tooling.dependencies ?? {}, "semver")
      && !Object.hasOwn(tooling.optionalDependencies ?? {}, "semver") && !Object.hasOwn(tooling.overrides ?? {}, "semver")
      && toolingLock?.lockfileVersion === 3 && toolingLock.packages?.[""]?.devDependencies?.semver === policyParser.version,
    "tooling:parser-declaration-mismatch");
    const parser = toolingLock.packages["node_modules/semver"];
    need(parser?.version === policyParser.version && parser.integrity === policyParser.integrity
      && parser.resolved === "https://registry.npmjs.org/semver/-/semver-7.8.6.tgz" && !parser.link
      && Object.keys(toolingLock.packages).filter((path) => path === "node_modules/semver" || path.endsWith("/node_modules/semver")).length === 1,
    "tooling:parser-lock-mismatch");
    need(lock?.lockfileVersion === 3 && lock.packages?.[""], "lockfile:invalid-shape");
    need(manifest && typeof manifest === "object" && !Array.isArray(manifest), "manifest:invalid-shape");
    // Keep the private test tool in its published range and outside
    // GHSA-g7r4-m6w7-qqqr, without changing the actual benchmark bundler.
    const overrides = { [`@remix-run/test@${heldRemixTest.version}`]: { esbuild: privateEsbuild.version } };
    need(canonical(manifest.overrides) === canonical(overrides), "manifest:unreviewed-overrides");
    for (const kind of ["dependencies", "devDependencies", "optionalDependencies"]) need(canonical(manifest[kind] ?? {}) === canonical(lock.packages[""][kind] ?? {}), `lockfile:root-${kind}-mismatch`);
    for (const [name, archive] of Object.entries(solidCompilerArchives)) {
      const path = `node_modules/${name}`, pkg = lock.packages[path];
      const { integrity } = archive;
      need(typeof integrity === "string" && pkg?.version === reviewedSolid2.version && pkg.optional === true && !pkg.link
        && pkg.resolved === `https://registry.npmjs.org/${name}/-/${name.split("/")[1]}-${reviewedSolid2.version}.tgz`
        && pkg.integrity === integrity && !dependencyKinds.some((kind) => Object.keys(pkg[kind] ?? {}).length)
        && ["os", "cpu", "libc"].every((key) => Object.hasOwn(pkg, key) === Object.hasOwn(archive, key)
          && canonical(pkg[key]) === canonical(archive[key]))
        && Object.keys(lock.packages).filter((key) => key === path || key.endsWith("/" + path)).length === 1,
      `lockfile:${name}:unreviewed-solid-compiler-binding`);
    }
    const resolvePackage = (from, name) => {
      need(/^(?:@[a-z0-9_.-]+\/)?[a-z0-9_.-]+$/i.test(name)
        && name.split("/").every((part) => ![".", "..", "node_modules"].includes(part)), "lockfile:invalid-package-name");
      let base = from;
      while (true) {
        const key = `${base ? base + "/" : ""}node_modules/${name}`;
        // Node skips a node_modules directory itself when walking ancestors.
        if (posix.basename(base) !== "node_modules" && Object.hasOwn(lock.packages, key)) return key;
        if (!base) return null;
        base = posix.dirname(base);
        if (base === ".") base = "";
      }
    };
    const remixTest = "node_modules/@remix-run/test";
    const remixTestEsbuild = `${remixTest}/node_modules/esbuild`;
    if (Object.hasOwn(lock.packages, remixTestEsbuild)) {
      const pkg = lock.packages[remixTestEsbuild];
      need(pkg?.version === privateEsbuild.version && !pkg.link && pkg.resolved === privateEsbuild.resolved
        && pkg.integrity === privateEsbuild.integrity, "lockfile:unreviewed-remix-test-esbuild-archive");
      const edges = Object.fromEntries(dependencyKinds.map((kind) => [kind, pkg[kind] ?? {}]));
      need(sha256(canonical(edges)) === privateEsbuild.dependencySha256, "lockfile:unreviewed-remix-test-esbuild-dependencies");
    }
    for (const app of selectedApps("client-heavy")) {
      const usesSolid2 = app === "solid";
      const closure = new Map(), pending = [], incompatible = [];
      for (const name of roots[app]) {
        const version = manifest.devDependencies?.[name];
        need(typeof version === "string" && /^\d+\.\d+\.\d+$/.test(version)
          && !Object.hasOwn(manifest.dependencies ?? {}, name) && !Object.hasOwn(manifest.optionalDependencies ?? {}, name), `manifest:${name}:non-exact-or-shadowed-root`);
        need(lock.packages[`node_modules/${name}`]?.version === version, `lockfile:${name}:root-version-mismatch`);
        pending.push(`node_modules/${name}`);
      }
      while (pending.length) {
        const path = pending.pop();
        if (closure.has(path)) continue;
        const pkg = lock.packages[path], name = path.slice(path.lastIndexOf("node_modules/") + 13);
        need(pkg && !pkg.link && typeof pkg.version === "string" && semver.valid(pkg.version) !== null, `lockfile:${name}:invalid-or-linked-package`);
        // Reject even unused shadows, except the private build tool npm resolves
        // for @remix-run/test's independently observed esbuild dependency.
        if (roots[app].includes(name) || Object.hasOwn(observations, name) || usesSolid2 && name === "@solidjs/signals") {
          need(Object.keys(lock.packages).filter((key) => key !== remixTestEsbuild
            && (key === `node_modules/${name}` || key.endsWith(`/node_modules/${name}`))).length === 1,
            `lockfile:${name}:ambiguous-resolution`);
        }
        // A latest root/compiler retains the dependency declarations actually
        // published for that version. Internal dependencies are supported pins,
        // not new independent latest targets (e.g. Vue's Babel parser 7).
        const observed = observations[name];
        if (observed?.version === pkg.version) {
          for (const kind of dependencyKinds) need(canonical(pkg[kind] ?? {}) === canonical(observed[kind] ?? {}),
            `lockfile:${name}:${kind}-differs-from-registry`);
          if (["svelte", "vue", "@vue/compiler-sfc"].includes(name)) {
            need(pkg.resolved === observed.dist.tarball && pkg.integrity === observed.dist.integrity,
              `lockfile:${name}:unreviewed-browser-archive`);
          }
        }
        const hold = heldPackages.get(name);
        if (hold) {
          const label = hold === heldRemixTest ? "remix-test" : name;
          const archiveError = hold === heldSvelte ? "lockfile:svelte:unreviewed-browser-archive" : `lockfile:unreviewed-${label}-archive`;
          need(path === `node_modules/${name}` && pkg.version === hold.version && pkg.resolved === hold.resolved
            && pkg.integrity === hold.integrity, archiveError);
          const edges = Object.fromEntries(dependencyKinds.map((kind) => [kind, pkg[kind] ?? {}]));
          need(sha256(canonical(edges)) === hold.dependencySha256, `lockfile:unreviewed-${label}-dependencies`);
        }
        if (usesSolid2 && roots.solid.includes(name) && (name !== "esbuild" || pkg.version === observations.esbuild.version)) {
          need(observed?.version === pkg.version && pkg.resolved === observed.dist.tarball
            && pkg.integrity === observed.dist.integrity, `lockfile:${name}:unreviewed-solid-2-archive`);
        }
        if (usesSolid2 && name === "@solidjs/signals") {
          need(path === "node_modules/@solidjs/signals"
            && Object.entries(solidSignals).every(([key, value]) => pkg[key] === value)
            && !dependencyKinds.some((kind) => Object.keys(pkg[kind] ?? {}).length),
          "lockfile:@solidjs/signals:unreviewed-solid-2-archive");
        }
        closure.set(path, { path, package: name, version: pkg.version });
        for (const [kind, edges] of [["dependency", pkg.dependencies], ["optional", pkg.optionalDependencies], ["peer", pkg.peerDependencies]]) {
          for (const dependency of Object.keys(edges ?? {})) {
            if (kind === "dependency" && Object.hasOwn(pkg.optionalDependencies ?? {}, dependency)) continue;
            const resolved = resolvePackage(path, dependency);
            const optional = kind === "optional" || kind === "peer" && pkg.peerDependenciesMeta?.[dependency]?.optional === true;
            need(resolved || optional, `lockfile:${dependency}:missing-${kind}`);
            const range = edges[dependency];
            need(typeof range === "string" && semver.validRange(range) !== null, `lockfile:${dependency}:invalid-${kind}-range`);
            if (resolved) {
              const version = lock.packages[resolved]?.version;
              if (resolved === remixTestEsbuild) {
                need(path === remixTest && kind === "dependency",
                  "lockfile:unreviewed-remix-test-esbuild-consumer");
              }
              if (typeof version !== "string" || !semver.satisfies(version, range)) incompatible.push({ from: path, kind, package: dependency, range, resolved, version });
              pending.push(resolved);
            }
          }
        }
      }
      const dependencies = [...closure.values()].sort((a, b) => a.path.localeCompare(b.path, "en"));
      const targets = [...roots[app], ...(app === "vue" ? ["@vue/compiler-sfc"] : [])];
      // Retain the existing explicit Babel-core target for EVERY actual graph
      // consumer. Do not invent a latest-all-transitives policy from metadata.
      if (dependencies.some((d) => d.package === "@babel/core") && !targets.includes("@babel/core")) targets.push("@babel/core");
      incompatible.sort((a, b) => canonical(a).localeCompare(canonical(b), "en"));
      const blockers = [...targets.flatMap((name) => !observations[name] ? [`latest-not-observed:${name}`]
        : dependencies.some((d) => d.package === name && d.path !== remixTestEsbuild
          && d.version !== observations[name].version) ? [`not-latest-stable:${name}`] : []),
      ...incompatible.map((edge) => `incompatible-${edge.kind}:${edge.from}:${edge.package}`)];
      const row = { app, roots: [...roots[app]], dependencies, status: blockers.length ? "blocked" : "satisfied",
        targets, incompatible,
        reason: blockers.length ? "latest-stable-closure-not-qualified" : null,
        latestStableEligible: blockers.length === 0, measurements: null, blockers };
      result.candidates.push(row);
    }
    result.valid = true;
    result.status = "blocked";
  } catch (error) { result.errors.push(error.message); result.candidates = []; }
  return result;
}
