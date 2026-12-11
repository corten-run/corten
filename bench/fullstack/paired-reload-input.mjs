import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { bounded, observeSave, probeSourcePath, replaceProbeSource, withProbeCleanup } from "./reload-probe.mjs";

// The smallest common edit on the two real home pages. The untimed first edit
// makes both headings literals before any timed save, without changing the titles.
export const heading = "Popular items";
const homeHeading = "main h1";
export const fixturePath = "examples/card-market/fixtures/smoke.json";
export const nextConfig = "bench/fullstack/apps/nextjs/tsconfig.json";
const nextLock = "bench/fullstack/apps/nextjs/package-lock.json";
export const pair = Object.freeze([
  Object.freeze({
    app: "corten", path: "examples/card-market/src/app.rs",
    anchor: "<h1>{t.home_title()}</h1>", literal: '"',
  }),
  Object.freeze({
    app: "nextjs", path: "bench/fullstack/apps/nextjs/app/page.tsx",
    anchor: `<h1>${heading}</h1>`, literal: "",
  }),
]);

/** @param {ReturnType<typeof import('./reload-probe.mjs').linkedProbeGit>} git */
export function pairedCheckout(git) {
  const changed = "The paired reload checkout has tracked changes other than the unstaged Next.js TypeScript config";
  const diffArgs = ["diff", "--raw", "-z", "--no-ext-diff", "--no-textconv", "--no-renames", "--ignore-submodules=none"];
  const commit = git(["rev-parse", "--verify", "HEAD"]);
  const indexPaths = git(["ls-files", "-v", "-z"]).split("\0").filter(Boolean);
  if (indexPaths.some((row) => !row.startsWith("H "))) {
    throw new Error("The paired reload checkout has hidden or unmerged index paths");
  }
  if (git([...diffArgs, "--cached", "--ita-visible-in-index", commit, "--"])) throw new Error(changed);
  // Allow repository line-ending normalization, not filters that can hide different source bytes.
  const transforming = ["filter", "ident", "working-tree-encoding"];
  const paths = Buffer.from(indexPaths.map((row) => row.slice(2) + "\0").join(""));
  const attrs = git(["check-attr", "--stdin", "-z", ...transforming], paths).split("\0");
  // check-attr prints the same value for a literal filter name and its no-filter sentinel.
  const ambiguousDriver = git(["config", "--null", "--name-only", "--list"]).split("\0")
    .some((key) => /^filter\.(unset|unspecified)\.(clean|process)$/.test(key));
  if (ambiguousDriver || attrs.length !== indexPaths.length * transforming.length * 3 + 1 ||
      attrs.some((value, i) => i % 3 === 2 && value !== "unspecified" && value !== "unset")) {
    throw new Error("The paired reload checkout has content-transforming Git attributes on tracked inputs");
  }
  // Seed a private index without cached file stats, so same-size, same-mtime edits still get read.
  const dir = mkdtempSync(join(tmpdir(), "corten-paired-index-"));
  let refusal;
  try {
    const index = join(dir, "index");
    const usingSnapshot = (/** @type {string[]} */ args) => git([
      "-c", "core.fsmonitor=false", "-c", "core.sparseCheckout=false", ...args,
    ], undefined, index);
    usingSnapshot(["read-tree", "--no-sparse-checkout", commit]);
    const diff = usingSnapshot([...diffArgs, "--"]);
    if (diff) {
      const [change, path, extra] = diff.split("\0");
      if (path !== nextConfig || !/^:(\d+) \1 [0-9a-f]+ [0-9a-f]+ M$/.test(change) || extra !== "") {
        throw new Error(changed);
      }
    }
  } catch (error) {
    refusal = { error };
    throw error;
  } finally {
    try {
      rmSync(dir, { recursive: true });
    } catch (error) {
      if (refusal) throw new AggregateError([refusal.error, error], "The probe also failed while removing its temporary Git index", { cause: refusal.error });
      throw error;
    }
  }
  return commit;
}

const sha256 = (/** @type {Buffer} */ bytes) => createHash("sha256").update(bytes).digest("hex");

/** Check the probe's Node, the actual Playwright resolution chain, and the Next CLI
 * installation named by the procedure. These are not attestations of either server.
 * @param {string} root
 * @param {(path: string) => {bytes: Buffer}} tracked
 * @param {string} runningNode */
export function pairedToolVersions(root, tracked, runningNode) {
  const node = tracked(".node-version").bytes.toString("utf8").trim();
  if (!/^\d+\.\d+\.\d+$/.test(node) || runningNode !== `v${node}`) {
    throw new Error("The paired reload probe needs the Node version in .node-version");
  }
  const harnessLock = tracked("package-lock.json").bytes;
  const appLock = tracked(nextLock).bytes;
  const harness = JSON.parse(harnessLock.toString("utf8"));
  const app = JSON.parse(appLock.toString("utf8"));
  const check = (/** @type {string} */ name, /** @type {unknown} */ expected, /** @type {() => string} */ resolve) => {
    const mismatch = `The installed ${name} manifest does not match the paired reload lock`;
    try {
      const file = resolve();
      const pkg = JSON.parse(readFileSync(file, "utf8"));
      if (typeof expected === "string" && /^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/.test(expected) &&
          pkg.name === name && pkg.version === expected) return { file, version: expected };
    } catch {
      // Absence, resolution failure and unreadable metadata all refuse the sample.
    }
    throw new Error(mismatch);
  };
  const fromProbe = createRequire(import.meta.url);
  const test = check("@playwright/test", harness?.packages?.["node_modules/@playwright/test"]?.version,
    () => fromProbe.resolve("@playwright/test/package.json"));
  const playwright = check("playwright", harness?.packages?.["node_modules/playwright"]?.version,
    () => createRequire(test.file).resolve("playwright/package.json"));
  const core = check("playwright-core", harness?.packages?.["node_modules/playwright-core"]?.version,
    () => createRequire(playwright.file).resolve("playwright-core/package.json"));
  const next = check("next", app?.packages?.["node_modules/next"]?.version,
    () => join(root, "bench/fullstack/apps/nextjs/node_modules/next/package.json"));
  return { node: runningNode, playwrightTest: test.version, playwright: playwright.version,
    playwrightCore: core.version, next: next.version, harnessLockSha256: sha256(harnessLock) };
}

/** @param {string} root @param {ReturnType<typeof import('./reload-probe.mjs').linkedProbeGit>} git */
function pairedInputs(root, git) {
  const commit = pairedCheckout(git);
  const tracked = (/** @type {string} */ path) => {
    const file = probeSourcePath(root, path);
    const bytes = readFileSync(file);
    if (git(["hash-object", `--path=${path}`, "--stdin"], bytes) !== git(["rev-parse", `${commit}:${path}`])) {
      throw new Error(`The captured probe input ${path} differs from the committed source`);
    }
    return { file, bytes };
  };
  const fixture = tracked(fixturePath).bytes;
  const tools = {
    cargoLock: sha256(tracked("Cargo.lock").bytes),
    nextLock: sha256(tracked(nextLock).bytes),
    // Next dev may rewrite this file. Compare the effective bytes instead of HEAD.
    nextTypeScriptConfig: sha256(readFileSync(probeSourcePath(root, nextConfig))),
  };
  return { commit, tracked, fixture, fixtureSha256: sha256(fixture), tools };
}

/** Do not publish samples until the run has restored its sources and the inputs still agree.
 * @template T
 * @param {string} root @param {ReturnType<typeof import('./reload-probe.mjs').linkedProbeGit>} git
 * @param {(inputs: ReturnType<typeof pairedInputs>) => Promise<T>} run */
export async function withPairedCheckout(root, git, run) {
  const before = pairedInputs(root, git);
  const result = await run(before);
  const after = pairedInputs(root, git);
  if (before.commit !== after.commit || before.fixtureSha256 !== after.fixtureSha256 ||
      JSON.stringify(before.tools) !== JSON.stringify(after.tools)) {
    throw new Error("The checkout, fixture, or build inputs changed during the probe");
  }
  return result;
}

/** Admit before any samples and again after the callback has restored both sources.
 * @template T
 * @param {string} root @param {ReturnType<typeof import('./reload-probe.mjs').linkedProbeGit>} git
 * @param {string} runningNode
 * @param {(inputs: ReturnType<typeof pairedInputs>, versions: ReturnType<typeof pairedToolVersions>) => Promise<T>} sample */
export function withPairedReceipt(root, git, runningNode, sample) {
  return withPairedCheckout(root, git, async (inputs) => {
    const before = pairedToolVersions(root, inputs.tracked, runningNode);
    const receipt = await sample(inputs, before);
    const after = pairedToolVersions(root, inputs.tracked, runningNode);
    if (JSON.stringify(before) !== JSON.stringify(after)) {
      throw new Error("The paired reload toolchain changed during sampling");
    }
    return receipt;
  });
}

/** @param {typeof pair[number]} input @param {Buffer} original */
export function headingEdit(input, original) {
  const anchor = Buffer.from(input.anchor);
  const at = original.indexOf(anchor);
  if (at < 0 || original.indexOf(anchor, at + anchor.length) !== -1) {
    throw new Error(`${input.app} needs exactly one original home heading`);
  }
  const before = original.subarray(0, at);
  const after = original.subarray(at + anchor.length);
  return (/** @type {string} */ next) => {
    if (!/^[A-Za-z0-9 -]+$/.test(next)) throw new Error("The sample heading must be plain ASCII text");
    const literal = input.literal;
    return Buffer.concat([before, Buffer.from(`<h1>${literal}${next}${literal}</h1>`), after]);
  };
}

/** @param {number} round One-based index. Reverse the starting app in the next round. */
export function pairOrder(round) {
  return round % 2 === 1 ? pair : [...pair].reverse();
}

/** @param {typeof pair[number]} input @param {Buffer} original
 * @param {() => string} path @param {import('./reload-probe.mjs').ProbeLock} lock */
export function sourceEdit(input, original, path, lock) {
  const edit = headingEdit(input, original);
  let current = original;
  const save = (/** @type {Buffer} */ bytes) => {
    replaceProbeSource(lock, path(), current, bytes);
    current = bytes;
  };
  return {
    save: (/** @type {string} */ text) => save(edit(text)),
    restore: () => {
      if (!readFileSync(path()).equals(original)) save(original);
    },
  };
}

/**
 * Failure restoring one source must not skip the other. Never return rows until both settle.
 * @template T
 * @param {ReturnType<typeof sourceEdit>} corten @param {ReturnType<typeof sourceEdit>} next
 * @param {() => Promise<T>} run
 */
export function withPairedSaves(corten, next, run) {
  return withProbeCleanup(
    () => withProbeCleanup(run, next.restore, "restoring Next.js source"),
    corten.restore, "restoring Corten source",
  );
}

/** @param {Buffer} fixture */
export function expectedShelf(fixture) {
  const items = Object.entries(JSON.parse(fixture.toString("utf8")));
  // This is a small shared home fixture, not a general catalog comparison. Refuse
  // ids outside the 50 both homes can list rather than applying two shelf policies.
  if (!items.length || items.some(([id, item]) => !/^item_(?:[1-9]|[1-4][0-9]|50)$/.test(id) ||
      item?.catalog_item_id !== id || typeof item.title !== "string" || !item.title)) {
    throw new Error("The matched home fixture needs named items from item_1 through item_50");
  }
  return items.sort(([a], [b]) => a.length - b.length || a.localeCompare(b))
    .map(([id, item]) => ({ href: `/items/${id}`, title: item.title }));
}

/** Runs in Chromium. The timed read returns only the matching document root.
 * @param {{home: string, homeHeading: string, edit: {before: string, after: string} | null,
 *   observedRoot?: Node | null, headingOnly?: boolean}} input */
function readShelfDocument({ home, homeHeading, edit, observedRoot, headingOnly }) {
  const homeMatches = location.href === home;
  const visible = (/** @type {Element} */ element) => {
    const { width, height } = element.getBoundingClientRect();
    return width > 0 && height > 0 && element.checkVisibility({ visibilityProperty: true, opacityProperty: true });
  };
  /** @type {CanvasRenderingContext2D | null | undefined} */
  let context;
  const colors = new Map();
  const textRange = document.createRange();
  const visibleText = (/** @type {Element} */ element) => {
    if (!visible(element)) return false;
    textRange.selectNodeContents(element);
    if (![...textRange.getClientRects()].some(({ width, height }) => width > 0 && height > 0)) return false;
    if (context === undefined) {
      const pixel = document.createElement("canvas");
      pixel.width = pixel.height = 1;
      context = pixel.getContext("2d", { willReadFrequently: true });
    }
    if (!context) return false;
    const color = getComputedStyle(element).webkitTextFillColor;
    if (!colors.has(color)) {
      // Let Chromium parse its computed color, including modern color spaces.
      context.clearRect(0, 0, 1, 1);
      context.fillStyle = "transparent";
      context.fillStyle = color;
      context.fillRect(0, 0, 1, 1);
      colors.set(color, context.getImageData(0, 0, 1, 1).data[3] > 0);
    }
    return colors.get(color);
  };
  const headings = edit ? document.querySelectorAll(homeHeading) : [];
  const [heading] = headings;
  const headingMatches = !edit || (headings.length === 1 && heading instanceof HTMLHeadingElement &&
    heading.childElementCount === 0 && heading.innerText.trim() === edit.after &&
    edit.after !== edit.before && visibleText(heading));
  if (headingOnly) return homeMatches && headingMatches && visible(document.documentElement)
    ? document.documentElement : false;
  const rendered = [];
  for (const link of document.querySelectorAll("main a[href]")) {
    const destination = link instanceof HTMLAnchorElement ? URL.parse(link.href) : null;
    if (!destination?.pathname.startsWith("/items/")) continue;
    const title = link.querySelector("strong");
    const href = destination.href === new URL(destination.pathname, home).href ? destination.pathname : null;
    rendered.push({ href, title: title && title.childElementCount === 0 && visible(link) && visibleText(title)
      ? title.innerText : undefined });
  }
  return { rendered, headingMatches, homeMatches, sameDocument: !observedRoot || observedRoot.ownerDocument === document };
}

/** @param {import('@playwright/test').Page} page @param {ReturnType<typeof expectedShelf>} expected
 * @param {string} app @param {number} timeoutMs @param {string} home
 * @param {{before: string, after: string}} [edit]
 * @param {import('@playwright/test').ElementHandle<Node> | null} [observedRoot] */
export async function verifyShelf(page, expected, app, timeoutMs, home, edit, observedRoot = null) {
  const receipt = await bounded(() => page.evaluate(readShelfDocument,
    { home, homeHeading, edit: edit ? { before: edit.before, after: edit.after } : null, observedRoot }).catch((error) => {
    if (!observedRoot) throw error;
    throw new Error(`${app} could not read the observed document for the fixture check`, { cause: error });
  }),
  timeoutMs, `Reading the ${app} fixture shelf timed out`);
  if (!receipt || !("rendered" in receipt)) throw new Error(`${app} did not read the matched fixture shelf`);
  const { rendered, headingMatches, homeMatches, sameDocument } = receipt;
  if (!sameDocument) throw new Error(`${app} did not retain the observed document for the fixture check`);
  if (!homeMatches) throw new Error(`${app} did not retain its configured home URL during the fixture check`);
  if (!headingMatches) throw new Error(`${app} did not retain the edited heading with the matched fixture shelf`);
  if (rendered.length !== expected.length || rendered.some(({ href, title }, i) =>
    href !== expected[i].href || title !== expected[i].title)) {
    throw new Error(`${app} did not render the matched fixture shelf`);
  }
}

/** @param {Parameters<typeof observeSave>[0]} page
 * @param {Parameters<typeof observeSave>[1] & {app: string, home: string, shelf: ReturnType<typeof expectedShelf>}} sample
 * @param {() => number} [now] */
export async function observePairedSave(page, { app, home, shelf, ...edit }, now) {
  const waitForHeading = (/** @type {string} */ before, /** @type {string} */ after,
      /** @type {number} */ timeout, /** @type {string} */ message) => {
    let abandoned = false;
    return bounded(async () => {
      const handle = await page.waitForFunction(readShelfDocument, {
        home, homeHeading, edit: { before, after }, headingOnly: true,
      }, { timeout }).catch((error) => {
        if (error.name !== "TimeoutError") throw error;
        throw Object.assign(new Error(message, { cause: error }), { name: "TimeoutError" });
      });
      const element = handle.asElement();
      if (abandoned || !element) await handle.dispose();
      if (!element) throw new Error(`${app} did not capture the observed document`);
      return element;
    }, timeout, message).finally(() => { abandoned = true; });
  };
  /** @type {import('@playwright/test').ElementHandle<Node> | null} */
  let root = null;
  /** @type {import('@playwright/test').ElementHandle<Node> | null} */
  let original = null;
  const main = page.mainFrame();
  let navigated = false;
  const recordNavigation = (/** @type {import('@playwright/test').Frame} */ frame) => {
    if (frame === main) navigated = true;
  };
  const release = (/** @type {typeof root} */ handle, /** @type {string} */ message) =>
    handle ? bounded(() => handle.dispose(), edit.timeoutMs, message) : Promise.resolve();
  return withProbeCleanup(() => observeSave(page, edit, now, {
    headingSelector: homeHeading,
    async preflight(_matched, timeout, message) {
      page.on("framenavigated", recordNavigation);
      original = await waitForHeading(edit.after, edit.before, timeout, message);
      return () => {
        page.off("framenavigated", recordNavigation);
        if (navigated) throw new Error(`${app} document navigated before the save`);
      };
    },
    async observe(_matched, timeout, message) {
      root = await waitForHeading(edit.before, edit.after, timeout, message);
    },
    async confirm() {
      if (!root) throw new Error(`${app} did not capture the observed document`);
      await verifyShelf(page, shelf, app, edit.timeoutMs, home, edit, root);
    },
  }), async () => {
    page.off("framenavigated", recordNavigation);
    await withProbeCleanup(() => release(root, "Releasing the observed document timed out"),
      () => release(original, "Releasing the original document timed out"), "releasing the original document");
  }, "releasing the probe documents");
}
