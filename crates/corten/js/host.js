// @ts-check
// corten/host: a view's side of an MCP Apps host (the 2026-01-26 specification), for a view an
// agent tool serves as a `ui://` resource (`agent::Ui::view`). The host frames the document on
// another origin and talks to it in JSON-RPC over postMessage; this module does the handshake as
// the document loads, answers the host's pings and teardown, tells the host the document's size
// when it changes, hands a link to the host to open and keeps a form from leaving the frame, and
// gives a script the tool's input and result, the host's context and the server's other tools as
// functions. On a page (not such a document) the module is the same functions doing nothing:
// `shown` and `context` never call back, and `call` and `openLink` reject, so a component a page
// and a view share needs no branch.
import { EMBED } from "./full.js";
import { fragmentOf } from "./fragment.js";

/** The specification this speaks. */
const PROTOCOL = "2026-01-26";
/**
 * The host's window, in a document Corten wrote for one (the embed build) that is framed. A page
 * another site frames is not one: it posts nothing to its parent.
 */
const HOST = EMBED && window.parent !== window ? window.parent : null;

/**
 * @typedef {{ type: string, text?: string }} Content
 * @typedef {{ content?: Content[], structuredContent?: unknown, isError?: boolean }} ToolResult a `CallToolResult`
 * @typedef {{ theme?: "light" | "dark", displayMode?: string, locale?: string, toolInfo?: { tool: { name: string } }, containerDimensions?: Record<string, number>, [key: string]: unknown }} HostContext
 * @typedef {{ jsonrpc: "2.0", id?: number | string, method?: string, params?: unknown, result?: unknown, error?: { code: number, message: string } }} Message
 */

/**
 * What each of the app's tools takes and gives, by its name: `corten::types` writes an app's into
 * this interface (`Types::tools`, in types/app.d.ts) from the server's own input and output types,
 * so `shown` and `call` are checked against them.
 * @typedef {import("corten/tools").Tools} Tools
 */

/** What a call or a link outside a host rejects with. */
const OUTSIDE = "corten: not in an MCP Apps host";

/** Requests the host has not answered, by id. @type {Map<number, [(result: unknown) => void, (error: Error) => void]>} */
const waiting = new Map();
let last = 0;

/** @param {Omit<Message, "jsonrpc">} message */
const send = (message) => HOST?.postMessage({ jsonrpc: "2.0", ...message }, "*");

/**
 * Asks the host, which answers or refuses. An aborted `signal` rejects with its reason and tells
 * the host the request is cancelled.
 * @param {string} method @param {unknown} params @param {AbortSignal} [signal] @returns {Promise<unknown>}
 */
function request(method, params, signal) {
  return new Promise((resolve, reject) => {
    if (!HOST) return reject(new Error(OUTSIDE));
    if (signal?.aborted) return reject(signal.reason);
    const id = ++last;
    const abort = () => {
      if (!waiting.delete(id)) return;
      send({ method: "notifications/cancelled", params: { requestId: id } });
      reject(signal?.reason);
    };
    // A signal may outlive many calls: each answered one stops listening to it.
    const settled = () => signal?.removeEventListener("abort", abort);
    waiting.set(id, [
      (result) => (settled(), resolve(result)),
      (error) => (settled(), reject(error)),
    ]);
    signal?.addEventListener("abort", abort, { once: true });
    send({ id, method, params });
  });
}

/** The text of a result's content: what a failed tool says. @param {ToolResult} result */
const textOf = (result) => (result.content ?? []).map((c) => c.text ?? "").join("\n");

/** What the host has sent, for a script that asks after it arrived (`on:connect` runs after the handshake may have). */
/** @type {{ input?: unknown, result?: ToolResult, cancelled?: string }} */
const seen = {};
/** The host's context, once the handshake has it; each change merged in. @type {HostContext | undefined} */
let hostContext;

/**
 * @typedef {{ tool: string, input?: (input: unknown) => void, result?: (output: unknown, whole: ToolResult) => void, failed?: (message: string) => void, cancelled?: (reason: string) => void }} Shown
 */
/** @type {Set<Shown>} */
const showing = new Set();
/** @type {Set<(context: HostContext) => void>} */
const following = new Set();

/** Whether the view was opened for `tool`: a host that does not say which leaves every `shown` told. @param {string} tool */
const opened = (tool) => (hostContext?.toolInfo?.tool.name ?? tool) === tool;

/** Tells `to` the part of {@link seen} named `what`. @param {Shown} to @param {"input" | "result" | "cancelled"} what */
function tell(to, what) {
  if (!opened(to.tool)) return;
  if (what === "input") to.input?.(seen.input);
  else if (what === "cancelled") to.cancelled?.(seen.cancelled ?? "");
  else if (seen.result?.isError) to.failed?.(textOf(seen.result));
  else if (seen.result) to.result?.(seen.result.structuredContent, seen.result);
}

/**
 * Tells a script what the host shows this view for: the call to `tool` that opened it. `input` is
 * called with the tool's arguments, `result` with its output (the tool's `structuredContent`, then
 * the whole result), `failed` with the text of a result that is an error, `cancelled` with the
 * reason when the call was. What arrived before the script asked is told at once, so an
 * `on:connect` handler misses nothing. Lasting: it tells until `signal` aborts.
 * @template {keyof Tools} T
 * @param {T} tool
 * @param {{ input?: (input: Tools[T]["input"]) => void, result?: (output: Tools[T]["output"], whole: ToolResult) => void, failed?: (message: string) => void, cancelled?: (reason: string) => void }} handlers
 * @param {{ signal?: AbortSignal }} [options]
 * @returns {void}
 */
export function shown(tool, handlers, { signal } = {}) {
  if (!HOST || signal?.aborted) return;
  // Kept without the tool's own types: only this call knows them.
  const to = /** @type {Shown} */ (/** @type {unknown} */ ({ tool, ...handlers }));
  showing.add(to);
  signal?.addEventListener("abort", () => showing.delete(to), { once: true });
  if ("input" in seen) tell(to, "input");
  if ("result" in seen) tell(to, "result");
  if ("cancelled" in seen) tell(to, "cancelled");
}

/**
 * Calls `each` with the host's context (its theme, display mode, locale, the container's
 * dimensions) once the handshake has it and again whenever the host changes it, until `signal`
 * aborts.
 * @param {(context: HostContext) => void} each @param {{ signal?: AbortSignal }} [options]
 * @returns {void}
 */
export function context(each, { signal } = {}) {
  if (!HOST || signal?.aborted) return;
  following.add(each);
  signal?.addEventListener("abort", () => following.delete(each), { once: true });
  if (hostContext) each(hostContext);
}

/**
 * Calls another of the server's tools through the host, which may ask the user first. Resolves to
 * the tool's output; rejects with what the tool said when its result is an error, and with the
 * host's reason when it refuses the call.
 * @template {keyof Tools} T
 * @param {T} tool @param {Tools[T]["input"]} args @param {{ signal?: AbortSignal }} [options]
 * @returns {Promise<Tools[T]["output"]>}
 */
export async function call(tool, args, { signal } = {}) {
  const result = /** @type {ToolResult} */ (await request("tools/call", { name: tool, arguments: args }, signal));
  if (result.isError) throw new Error(textOf(result));
  return /** @type {Tools[T]["output"]} */ (result.structuredContent);
}

/**
 * The app's own origin, which the document names (`<meta name="corten-origin">`): its links are
 * written as paths, and the frame's base is the host's sandbox.
 */
const origin = () => document.querySelector('meta[name="corten-origin"]')?.getAttribute("content") ?? undefined;

/**
 * Asks the host to open `url` in the user's browser: a link in the view cannot be followed in its
 * frame. A path is the app's, read against its origin as a link's is. Rejects when the host
 * refuses.
 * @param {string | URL} url @returns {Promise<void>}
 */
export async function openLink(url) {
  if (!HOST) throw new Error(OUTSIDE);
  await request("ui/open-link", { url: new URL(String(url), origin()).href });
}

if (HOST) {
  addEventListener("message", (event) => {
    if (event.source !== HOST) return;
    /** @type {Message} */
    const message = event.data;
    if (message?.jsonrpc !== "2.0") return;
    const { id, method, params } = message;
    if (method === undefined) {
      const asked = waiting.get(/** @type {number} */ (id));
      if (!asked) return;
      waiting.delete(/** @type {number} */ (id));
      if (message.error) asked[1](new Error(message.error.message));
      else asked[0](message.result);
    } else if (id !== undefined) {
      // The host's own requests: a ping, and the teardown it waits on.
      if (method === "ping" || method === "ui/resource-teardown") send({ id, result: {} });
      else send({ id, error: { code: -32601, message: `no ${method}` } });
    } else if (method === "ui/notifications/tool-input") {
      seen.input = /** @type {{ arguments?: unknown } | undefined} */ (params)?.arguments;
      for (const to of showing) tell(to, "input");
    } else if (method === "ui/notifications/tool-result") {
      seen.result = /** @type {ToolResult} */ (params);
      for (const to of showing) tell(to, "result");
    } else if (method === "ui/notifications/tool-cancelled") {
      seen.cancelled = /** @type {{ reason?: string } | undefined} */ (params)?.reason ?? "";
      for (const to of showing) tell(to, "cancelled");
    } else if (method === "ui/notifications/host-context-changed") {
      const now = (hostContext = { ...hostContext, .../** @type {HostContext} */ (params) });
      for (const each of following) each(now);
    }
  });

  // A link is followed by the host: the frame may not leave its document (the sandbox's
  // `frame-src`) or open a window (no `allow-popups`), and its base is the sandbox's, not the app's.
  // Each element whose click the browser would follow is one: `<a>`, an image map's `<area>`, and
  // SVG's `<a>`, by its `href` or, without one, its `xlink:href` (SVG 2, linking). The event's path
  // holds one in an open shadow tree, whose clicks reach the document with its host as the target.
  addEventListener("click", (event) => {
    const link = /** @type {Element | undefined} */ (event.composedPath().find((node) => node instanceof Element && node.matches("a[*|href], area[href]")));
    const href = link?.getAttribute("href") ?? link?.getAttributeNS("http://www.w3.org/1999/xlink", "href") ?? "";
    if (!link || event.defaultPrevented) return;
    // A fragment of this document scrolls the view, as on a page, but in script: a host whose
    // proxy loads the view with `srcdoc` would have the browser navigate the frame to the proxy's
    // URL, which the sandbox refuses. The target is found as the browser finds it: an id or
    // `<a name>`, first as written and then percent-decoded as UTF-8, then the top for `#` and
    // `#top`. Since nothing navigates, `:target` is not set.
    if (href.startsWith("#")) {
      event.preventDefault();
      const id = href.slice(1);
      const found = fragmentOf(id);
      // HTML, SVG and MathML elements have `focus`; `Element` does not say so.
      const target = /** @type {(Element & { focus?: HTMLElement["focus"] }) | null} */ (found);
      if (target) {
        target.scrollIntoView();
        // A skip link moves the keyboard's starting point, as the browser's does: a target that
        // can take focus (`tabindex`, a control, a link) takes it.
        target.focus?.({ preventScroll: true });
      } else if (!id || id.toLowerCase() === "top") {
        scrollTo(0, 0);
      }
      return;
    }
    if (!origin()) return;
    event.preventDefault();
    openLink(href).catch((error) => console.error("corten: the host did not open the link", error));
  });

  // A form no handler took is not sent: its submit would navigate the frame to the sandbox's
  // origin, which the sandbox refuses, and the host would be left showing an error in place of
  // the view. A write goes through a tool (`call`). A `method="dialog"` form only closes its
  // dialog, in the document, so it is left alone.
  addEventListener("submit", (event) => {
    const form = event.target instanceof HTMLFormElement ? event.target : null;
    const method = event.submitter?.getAttribute("formmethod") ?? form?.getAttribute("method") ?? "";
    if (method.toLowerCase() !== "dialog") event.preventDefault();
  });

  // The view's name, which the document gives (`<meta name="corten-app">`); the spec asks a version
  // too, and a view has none of its own.
  const name = document.querySelector('meta[name="corten-app"]')?.getAttribute("content") ?? "corten";
  request("ui/initialize", { appInfo: { name, version: "1" }, appCapabilities: {}, protocolVersion: PROTOCOL }).then(
    (result) => {
      const now = (hostContext = /** @type {{ hostContext?: HostContext }} */ (result).hostContext ?? {});
      send({ method: "ui/notifications/initialized", params: {} });
      for (const each of following) each(now);
      // The document's size, whenever its content's changes: the host sizes the frame from it. The
      // height is the content's, not the frame's (the root is as tall as what it holds unless a
      // stylesheet says otherwise). apps.mdx lists `width` as a number the message has, so it is
      // the content's too (`scrollWidth`, the frame's width unless something overflows it).
      let width = 0;
      let height = 0;
      const root = document.documentElement;
      new ResizeObserver(() => {
        const w = Math.ceil(root.scrollWidth);
        const h = Math.ceil(root.getBoundingClientRect().height);
        if (w === width && h === height) return;
        send({ method: "ui/notifications/size-changed", params: { width: (width = w), height: (height = h) } });
      }).observe(root);
    },
    (error) => console.error("corten: the host refused the view", error),
  );
}
