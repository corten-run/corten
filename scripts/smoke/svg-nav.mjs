import { readFile } from "node:fs/promises";
import { driverStep, reportChecksAfter, withPage, check, skip } from "./helpers.mjs";

/** @param {import("@playwright/test").Browser} browser @param {typeof check} [output] @param {Buffer} [bundle] */
export async function svgNavigation(browser, output = check, bundle) {
  const origin = "http://127.0.0.1";
  const runtime = bundle ?? await readFile(new URL("../../crates/corten/js/dist/corten.js", import.meta.url));
  const shell = `<title>SVG navigation</title><meta name="corten-shell" content="fixture"><script type="module" src="${origin}/runtime.js"></script>`;
  const csp = { "content-security-policy": "script-src 'self'; require-trusted-types-for 'script'; trusted-types corten" };
  const mark = (/** @type {boolean} */ on) => on ? ' aria-current="page"' : "";
  const section = '<a id="section" href="/" data-nav="section" data-nav-group="tree+">Section</a>';
  const group = 'data-nav data-nav-group="tree+" data-nav-also="/older/current"';
  const managed = (/** @type {boolean} */ on) => `<a id="svg" href="/items/./current?view=1#pin" ${group}${mark(on)}><text>Item</text></a>`;
  const peer = (/** @type {boolean} */ on) => `<a id="peer" href="/items/current" ${group}${mark(on)}>Peer</a>`;
  const foreign = (/** @type {boolean} */ on) => `<foreignObject><a id="foreign" href="/home" data-nav${mark(on)}>Home</a></foreignObject>`;
  const part = (/** @type {string} */ id, /** @type {string} */ html) =>
    `<nav id="${id}" data-corten-page>${html}<input name="${id}" value="draft"></nav>`;
  const owned = (/** @type {string} */ id, /** @type {boolean} */ on) => `<a id="${id}" href="/items/current"${mark(on)}><text>Owned</text></a>`;
  const patchPanel = (/** @type {boolean} */ after) => `<div id="patch-panel"><input name="patch-draft" value="draft">${after
    ? '<svg><a id="patch-current" href="/items/current" data-nav></a><a id="patch-other" href="/home" data-nav aria-current="page"></a>' + owned("patch-owned", true) + '</svg>'
    : '<span>Before patch</span>'}</div>`;
  const rejected = ["//[", "/\\site.invalid", "/&#9;/site.invalid", "url", "?tab=2", "#here", "http://127.0.0.1/url"];
  const baseCases = [
    { name: "SVG URL resolution uses href, not xlink:href, and keeps the existing path admission", href: "/elsewhere/", uri: `${origin}/elsewhere/`, current: "page" },
    { name: "a malformed base element cannot abort ranking", href: "http://[", uri: `${origin}/url`, current: "fallback" },
    { name: "a cross-origin base cannot make a marked SVG link current", href: "https://elsewhere.invalid/", uri: "https://elsewhere.invalid/", current: "-" },
    { name: "an opaque base makes a marked SVG link ineligible without throwing", href: "mailto:test@example.invalid", uri: "mailto:test@example.invalid", current: "-" },
  ];
  /** @type {string[]} */
  const modes = [];
  /** @type {string[]} */
  const errors = [];
  await reportChecksAfter((report) => withPage(browser, "SVG navigation", async (page) => {
    page.on("pageerror", (error) => errors.push(error.message));
    await page.route("**/*", (route) => {
      const request = route.request();
      const { origin: from, pathname: path } = new URL(request.url());
      if (from !== origin) return route.abort();
      if (path === "/runtime.js") return route.fulfill({ contentType: "text/javascript", body: runtime });
      if (path === "/hidden.js") return route.fulfill({ contentType: "text/javascript", body:
        `const html = document.querySelector("#ordered a"), math = document.getElementById("owned-math");
        document.querySelector("#void-child").append(html.cloneNode(true));
        const ns = html.namespaceURI;
        Object.defineProperty(html, "namespaceURI", { value: math.namespaceURI });
        Object.defineProperty(math, "namespaceURI", { value: ns });` });
      if (path === "/namespace") return route.fulfill({ contentType: "text/html", headers: csp,
        body: `<!doctype html>${shell}<main>
          <a id="html-mark" data-corten-page data-nav href="/namespace"><!--${mark(true)}--></a>
          <nav id="svg-region" data-corten-page><!--${mark(true)}--><svg><a id="svg-mark" data-nav href="/namespace"></a></svg></nav>
          </main><script src="/namespace.js"></script>` });
      if (path === "/namespace.js") return route.fulfill({ contentType: "text/javascript", body: `
        const ns = "urn:test:nav", name = "aria-current";
        window.navNamespaceReads = {};
        for (const link of document.querySelectorAll("a[data-nav]")) {
          if (location.search === "?other") link.setAttribute("href", "/home");
          link.setAttributeNS(ns, name, "step");
          if (location.search !== "?unmarked") link.setAttributeNS(null, name, "page");
          window.navNamespaceReads[link.id] = [];
        }
        const outer = Object.getOwnPropertyDescriptor(Element.prototype, "outerHTML");
        Object.defineProperty(Element.prototype, "outerHTML", { ...outer, get() {
          const html = outer.get.call(this);
          if (this.id === "html-mark" || this.id === "svg-region") {
            const link = this.id === "html-mark" ? this : this.querySelector("a");
            window.navNamespaceReads[link.id].push({ copy: this.ownerDocument !== document, html,
              attrs: [link.getAttributeNS(ns, name), link.getAttributeNS(null, name)] });
          }
          return html;
        } });` });
      if (path === "/favicon.ico") return route.fulfill({ status: 204 });
      if (path === "/ties") return route.fulfill({ contentType: "text/html", headers: csp, body: `<!doctype html>${shell}<main>
        <a href="/other" data-nav data-nav-group="ties+" data-nav-order="-" data-nav-also="/ties">Alias</a>
        <a href="/ties" data-nav data-nav-group="ties+" data-nav-order="1">Later entry</a>
        <svg><a id="svg-winner" href="/ties" data-nav data-nav-group="ties+" data-nav-order="0"><text>Winner</text></a></svg>
        <a id="html-copy" href="/ties" data-nav data-nav-group="ties+" data-nav-order="0">Same entry</a></main>` });
      if (path === "/adopt") return route.fulfill({ contentType: "text/html", headers: csp,
        body: `<!doctype html>${shell}<iframe></iframe><main><a href="/adopt/after" data-no-prefetch>Next</a></main>` });
      if (path === "/adopt/after") return route.fulfill({ contentType: "text/html", headers: { "corten-page": "1" }, body: "<h1>After adoption</h1>" });
      if (path === "/url") {
        const test = baseCases[Number(request.headers()["x-base-case"])];
        return route.fulfill({ contentType: "text/html", headers: csp, body: `<!doctype html><base href="${test.href}">${shell}<main><svg>
          <a id="base-link" href="/dot/../url?x=1#point" xlink:href="/wrong" data-nav${mark(test.current !== "page")}></a>
          <a id="legacy" xlink:href="/url" data-nav aria-current="location"></a>
          ${rejected.map((href) => `<a class="invalid" href="${href}" data-nav data-nav-group="invalid+" data-nav-also="/url" aria-current="page"></a>`).join("")}
          </svg><math><a id="math" href="/url" data-nav aria-current="step"></a></math></main>` });
      }
      const mode = request.headers().corten;
      if (mode) modes.push(mode);
      if (path === "/patch") return route.fulfill({ contentType: "text/html", headers: { "corten-patch": "1" }, body: patchPanel(true) });
      const home = path === "/home";
      const written = path === "/write" || path === "/write-unmark";
      // The retained region's only server changes are runtime-owned marks. The separate
      // region's SVG mark belongs to the server and must cause it to be drawn again.
      const markedSection = section.replace(">Section", `${mark(true)}>Section`);
      const retained = part("retained", `<!--${markedSection}-->` + (home ? markedSection : section) +
        `<svg>${managed(!home)}${foreign(home && mode === "nav")}${owned("stable-owned", true)}</svg>` + peer(!home));
      const ownedMark = mark(home || path === "/write");
      const parts = retained + part("solo-region", `<a href="/home" data-nav${mark(home)}>Solo</a>`) +
        part("ordered", `<a href="/home" data-nav${mark(home)}>Home</a>` + owned("between", true) +
          `<a href="/items/current" data-nav${mark(!home)}>Item</a>` + owned("last", true)) +
        // On the first snapshot a DOM child of the input has a real mark but no serialized
        // bytes. It must not be paired with the mark in the comment ahead of it.
        part("hidden-mark", `<!--${mark(home)}--><input id="void-child"><a data-nav href="/home"${mark(true)}>Home</a>`) +
        part("two-region", ["First", "Second"].map((label) =>
          `<a href="/items/current" data-nav data-nav-group="${label}+" data-nav-also="/older/current"${mark(home)}>${label}</a>`).join("")) +
        part("comment-region", `<!--<a href="/home" data-nav=""${ownedMark}>Comment</a>-->`) +
        part("owned-region", `<svg>${owned("owned", home || written)}</svg>`) +
        part("label-region", `<a id="owned-label" href="/items/current" title="Read about data-nav"${ownedMark}>Label</a>`) +
        part("lookalike-region", `<a id="owned-lookalike" href="/items/current" data-nav-extra="manual"${ownedMark}>Lookalike</a>`) +
        part("xlink-region", `<svg><a id="owned-xlink" xlink:href="/items/current" data-nav${ownedMark}><text>Legacy</text></a></svg>`) +
        part("math-region", `<math><a id="owned-math" href="/items/current" data-nav${ownedMark}>Math</a></math><a data-nav href="/home"${mark(true)}>Home</a>`);
      const body = `<h1>${written ? "Written" : path}</h1><a id="go" href="/items/current" data-no-prefetch>Item</a><a id="alias" href="/older/current" data-no-prefetch>Alias</a>
        ${home ? '<form name="implementation"></form>' : ""}
        <form method="post" action="/write" data-patch><button>Save</button></form>
        <form method="post" action="/write-unmark" data-patch><button>Save without marks</button></form>
        <form method="post" action="/patch" data-patch><button>Patch</button></form>${patchPanel(false)}`;
      return route.fulfill({
        contentType: "text/html",
        headers: mode === "nav" ? { "corten-page": "1" } : written ? { "corten-shell": "fixture" } : csp,
        body: mode === "nav" ? parts + body : `<!doctype html>${shell}${parts}<main>${body}${home ? '<script src="/hidden.js"></script>' : ""}</main>`,
      });
    });
    await page.goto(`${origin}/home`);
    const state = () => page.evaluate(() => {
      const orderedKept = /** @type {any} */ (window).__ordered === document.getElementById("ordered");
      const hiddenComment = document.getElementById("hidden-mark")?.firstChild?.textContent;
      const kept = /** @type {any} */ (window).__retained === document.getElementById("retained");
      const ownedKept = /** @type {any} */ (window).__owned === document.getElementById("owned-region");
      const marks = ["section", "svg", "peer", "foreign", "stable-owned", "owned"].map((id) => document.getElementById(id)?.getAttribute("aria-current") ?? "-").join(" ");
      const ownedMarks = ["owned-label", "owned-lookalike", "owned-xlink", "owned-math"]
        .map((id) => document.getElementById(id)?.getAttribute("aria-current") ?? "-").join(" ");
      const comment = document.getElementById("retained")?.firstChild;
      const keptComment = comment instanceof Comment && comment.data.includes(' aria-current="page"');
      const soloKept = /** @type {any} */ (window).__solo === document.getElementById("solo-region");
      const soloMark = document.querySelector("#solo-region a")?.getAttribute("aria-current") ?? "-";
      const twoKept = /** @type {any} */ (window).__two === document.getElementById("two-region");
      const twoMarks = document.querySelectorAll('#two-region [aria-current="page"]').length;
      const appComment = document.getElementById("comment-region")?.firstChild;
      const commentMarked = appComment instanceof Comment && appComment.data.includes(' aria-current="page"');
      const drafts = Array.from(document.querySelectorAll("#retained input, #owned-region input"), (el) => /** @type {HTMLInputElement} */ (el).value).join(" ");
      return { kept, ownedKept, marks, ownedMarks, keptComment, soloKept, soloMark, twoKept, twoMarks, commentMarked, drafts, orderedKept, hiddenComment,
        foreignHTML: document.getElementById("foreign") instanceof HTMLAnchorElement };
    });
    const drawn = (/** @type {string} */ label) => page.waitForFunction((label) => document.querySelector("main h1")?.textContent === label, label);
    // The full-load fixture leaves foreignObject's link unmarked so only the runtime can mark it.
    const loaded = await state();
    report("an omitted marked link balances the serialized comment, not an attribute",
      loaded.hiddenComment === mark(true) && await driverStep("svgNavigation: page: evaluate", page.locator("#void-child").evaluate((input) =>
        input.querySelector("a[aria-current=page]") !== null && !input.outerHTML.includes("aria-current")), 30_000));
    const shadowed = await page.evaluate(() => document.implementation instanceof HTMLFormElement);
    report("a form named implementation does not stop the first snapshot",
      shadowed && loaded.marks === "page - - page page page" && !errors.length,
      JSON.stringify({ shadowed, marks: loaded.marks, errors }));
    report("full load ranks HTML and foreignObject HTML without touching app marks", loaded.marks === "page - - page page page" &&
      loaded.ownedMarks === "page page page page" && loaded.foreignHTML && !errors.length, JSON.stringify({ loaded, errors }));

    const swapNames = ["navigation", "whole write", "patch", "other nav address"];
    if (!(await page.evaluate(() => "navigation" in window))) {
      for (const name of swapNames) skip(`SVG nav after ${name}`, "no Navigation API");
      for (const kind of ["HTML", "SVG"]) skip(`navigation ranks an adopted ${kind} anchor`, "no Navigation API");
    } else {
      await driverStep("svgNavigation: page: fill", page.locator("#retained input").fill("retained-edit"), 30_000);
      await driverStep("svgNavigation: page: fill", page.locator("#owned-region input").fill("owned-edit"), 30_000);
      const remember = () => page.evaluate(() => {
        /** @type {any} */ (window).__ordered = document.getElementById("ordered");
        /** @type {any} */ (window).__retained = document.getElementById("retained");
        /** @type {any} */ (window).__owned = document.getElementById("owned-region");
        /** @type {any} */ (window).__solo = document.getElementById("solo-region");
        /** @type {any} */ (window).__two = document.getElementById("two-region");
      });
      const after = async (name, expected, marks) => {
        const seen = await state();
        report(`mixed mark order retains the region after ${name}`, seen.orderedKept, JSON.stringify(seen));
        report(`an omitted link cannot hide a changed comment after ${name}`, seen.hiddenComment === "", JSON.stringify(seen));
        report(`SVG nav after ${name}`, modes.join() === expected && seen.kept && !seen.ownedKept &&
          seen.marks === marks && seen.keptComment && seen.drafts === "retained-edit owned-edit" && !errors.length, JSON.stringify({ seen, modes, errors }));
        report(`app-owned nav marks after ${name}`, seen.ownedMarks === (name === "whole write" ? "page page page page" : "- - - -"),
          JSON.stringify(seen));
        report(`only the enrolled mark is ignored after ${name}`, seen.soloKept && seen.soloMark === "-" && seen.twoKept && seen.twoMarks === 2 &&
          seen.commentMarked === (name === "whole write"), JSON.stringify(seen));
      };
      await remember();
      const math = await driverStep("svgNavigation: math: elementHandle", page.locator("#math-region").elementHandle(), 30_000);
      await driverStep("svgNavigation: page: click", page.locator("#go").click(), 30_000);
      await drawn("/items/current");
      report("a foreign anchor reporting HTML cannot hide an app mark change",
        !!math && await driverStep("svgNavigation: math: evaluate", math.evaluate((old) => old !== document.getElementById("math-region") && !document.querySelector("#owned-math")?.hasAttribute("aria-current")), 30_000));
      report("an HTML anchor reporting MathML retains its region and is reranked",
        (await state()).orderedKept && await driverStep("svgNavigation: page: getAttribute", page.locator("#ordered a").first().getAttribute("aria-current"), 30_000) === null);
      await after("navigation", "nav", "- page page - page -");
      await remember();
      await driverStep("svgNavigation: page: click", page.getByRole("button", { name: "Save", exact: true }).click(), 30_000);
      await drawn("Written");
      await after("whole write", "nav,action", "- page page - page page");
      await driverStep("svgNavigation: page: fill", page.locator("#patch-panel input").fill("patch-edit"), 30_000);
      await driverStep("svgNavigation: page: click", page.getByRole("button", { name: "Patch" }).click(), 30_000);
      await driverStep("svgNavigation: page: waitFor", page.locator("#patch-current").waitFor({ state: "attached" }), 30_000);
      const patch = await driverStep("svgNavigation: patch: evaluate", page.locator("#patch-panel").evaluate((panel) => ({
        marks: Array.from(panel.querySelectorAll("a"), (a) => a.getAttribute("aria-current") ?? "-").join(" "),
        draft: panel.querySelector("input")?.value,
      })), 30_000);
      report("SVG nav after patch", modes.join() === "nav,action,action" && patch.marks === "page - page" && patch.draft === "patch-edit" && !errors.length,
        JSON.stringify({ patch, modes, errors }));
      await remember();
      await driverStep("svgNavigation: page: click", page.locator("#alias").click(), 30_000);
      await drawn("/older/current");
      await after("other nav address", "nav,action,action,nav", "- page page - page -");

      // Start at a fresh marked page so this control fails independently of the fragment swap.
      await page.goto(`${origin}/home`);
      await driverStep("svgNavigation: page: fill", page.locator("#retained input").fill("retained-edit"), 30_000);
      await driverStep("svgNavigation: page: fill", page.locator("#owned-region input").fill("owned-edit"), 30_000);
      await remember();
      await driverStep("svgNavigation: page: click", page.getByRole("button", { name: "Save without marks", exact: true }).click(), 30_000);
      await drawn("Written");
      const unmarked = await state();
      report("a whole-page write removes app-owned nav marks", unmarked.ownedMarks === "- - - -" &&
        unmarked.kept && unmarked.orderedKept && unmarked.hiddenComment === "" &&
        unmarked.drafts === "retained-edit owned-edit" && !errors.length, JSON.stringify({ unmarked, modes, errors }));

      for (const kind of ["HTML", "SVG"]) {
        errors.length = 0;
        await page.goto(`${origin}/adopt`);
        const adopted = await page.evaluate((kind) => {
          const child = /** @type {Document} */ (document.querySelector("iframe")?.contentDocument);
          const anchor = kind === "HTML" ? child.createElement("a") : child.createElementNS("http://www.w3.org/2000/svg", "a");
          anchor.id = "adopted";
          anchor.setAttribute("href", "/adopt/after");
          anchor.setAttribute("data-nav", "");
          document.body.prepend(document.adoptNode(anchor));
          return anchor.ownerDocument === document && !(anchor instanceof (kind === "HTML" ? HTMLAnchorElement : SVGAElement));
        }, kind);
        await driverStep("svgNavigation: page: click", page.getByRole("link", { name: "Next" }).click(), 30_000);
        await drawn("After adoption");
        const current = await driverStep("svgNavigation: current: getAttribute", page.locator("#adopted").getAttribute("aria-current"), 30_000);
        report(`navigation ranks an adopted ${kind} anchor`, adopted && current === "page" && !errors.length, JSON.stringify({ adopted, current, errors }));
      }
    }

    await page.goto(`${origin}/ties`);
    const winners = await driverStep("svgNavigation: winners: evaluateAll", page.locator("main [aria-current=page]").evaluateAll((links) => links.map((link) => link.id)));
    report("HTML and SVG copies agree on one winning entry ahead of an alias and a later entry",
      winners.join() === "svg-winner,html-copy" && !errors.length, JSON.stringify({ winners, errors }));
    for (const [i, test] of baseCases.entries()) {
      errors.length = 0;
      await driverStep("svgNavigation: page: setExtraHTTPHeaders", page.setExtraHTTPHeaders({ "x-base-case": String(i) }));
      await page.goto(`${origin}/url`);
      const seen = await driverStep("svgNavigation: seen: evaluate", page.locator("#base-link").evaluate((link) => ({
        uri: link.baseURI,
        current: link.getAttribute("aria-current") ?? "-",
        legacy: document.getElementById("legacy")?.getAttribute("aria-current"),
        math: document.getElementById("math")?.getAttribute("aria-current"),
        invalid: document.querySelectorAll(".invalid[aria-current]").length,
      })), 30_000);
      // With malformed <base> Firefox uses the document URL; Chromium and WebKit report about:blank.
      const baseOK = test.current === "fallback"
        ? (seen.uri === test.uri && seen.current === "page") || (seen.uri === "about:blank" && seen.current === "-")
        : seen.uri === test.uri && seen.current === test.current;
      report(test.name, baseOK && seen.legacy === "location" && seen.math === "step" &&
        seen.invalid === 0 && !errors.length, JSON.stringify({ seen, errors }));
    }
    errors.length = 0;
    const readNamespace = () => page.evaluate(() => {
      const reads = /** @type {Record<string, { copy: boolean, html: string, attrs: (string | null)[] }[]>} */ (
        /** @type {any} */ (window).navNamespaceReads);
      return Object.fromEntries(Object.entries(reads).map(([id, list]) => {
        const link = document.getElementById(id);
        return [id, { reads: list, afterRanking: [link?.getAttributeNS("urn:test:nav", "aria-current"),
          link?.getAttributeNS(null, "aria-current")] }];
      }));
    });
    await page.goto(`${origin}/namespace`);
    const marked = await readNamespace();
    await page.goto(`${origin}/namespace?unmarked`);
    const unmarked = await readNamespace();
    await page.goto(`${origin}/namespace?other`);
    const other = await readNamespace();
    for (const kind of ["html", "svg"]) {
      const withMark = marked[`${kind}-mark`], withoutMark = unmarked[`${kind}-mark`];
      const stripped = withMark.reads.find((read) => read.copy);
      report(`retained ${kind} nav compares equally with or without the runtime mark`,
        withMark.reads[0]?.copy === false && JSON.stringify(withMark.reads[0].attrs) === '["step","page"]' &&
        withoutMark.reads[0]?.copy === false && JSON.stringify(withoutMark.reads[0].attrs) === '["step",null]' &&
        stripped?.html === withoutMark.reads[0]?.html && JSON.stringify(stripped?.attrs) === '["step",null]' &&
        [withMark, withoutMark].every(({ afterRanking }) => JSON.stringify(afterRanking) === '["step","page"]') &&
        JSON.stringify(other[`${kind}-mark`].afterRanking) === '["step",null]' &&
        !errors.length, JSON.stringify({ withMark, withoutMark, other: other[`${kind}-mark`], errors }));
    }
  }), output);
}
