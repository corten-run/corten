// @ts-check
// The host page of the MCP Apps check (mcp-apps.mjs bundles it): an agent's chat as a web host
// draws a tool's view, with the official AppBridge (@modelcontextprotocol/ext-apps). The view is
// in the spec's two frames: an outer one at the sandbox origin, which writes the view's document
// into an inner one and passes messages through. The host reads the server through its own
// origin's /mcp, which mcp-apps.mjs forwards with the agent's token. What it saw is in
// `window.__host` for the smoke to read.
import { AppBridge, PostMessageTransport, getToolUiResourceUri } from "@modelcontextprotocol/ext-apps/app-bridge";

const params = new URLSearchParams(location.search);
const tool = params.get("tool") ?? "";
const args = JSON.parse(params.get("arguments") ?? "{}");
const sandbox = params.get("sandbox") ?? "";
// For the bridge's checks: the view's script also sets `globalThis.__view` to what it holds of
// Corten's (`shown`, `call` and the rest), and its policy's hash is made the new script's.
const expose = params.has("expose");

/** What the host saw, in order. */
const seen = {
  initialized: false,
  /** @type {number[]} */
  heights: [],
  /** @type {string[]} */
  links: [],
  /** @type {string[]} */
  calls: [],
  /** @type {string[]} */
  errors: [],
  /** The ids of the requests the view cancelled (`notifications/cancelled`). @type {unknown[]} */
  cancelled: [],
  /** @type {string | null} */
  resourceUri: null,
  torndown: false,
};
/** @type {any} */ (window).__host = seen;

let id = 0;
/** A JSON-RPC request to the server, through this origin. @param {string} method @param {object} params */
async function ask(method, params) {
  const res = await fetch("/mcp", {
    method: "POST",
    headers: { "content-type": "application/json", accept: "application/json, text/event-stream" },
    body: JSON.stringify({ jsonrpc: "2.0", id: (id += 1), method, params }),
  });
  const body = await res.json();
  if (body.error) throw new Error(`${method}: ${body.error.message}`);
  return body.result;
}

try {
  const { tools } = await ask("tools/list", {});
  const info = tools.find((/** @type {{ name: string }} */ t) => t.name === tool);
  const uri = getToolUiResourceUri(info);
  seen.resourceUri = uri ?? null;
  if (!uri) throw new Error(`${tool} has no view`);
  const { contents } = await ask("resources/read", { uri });
  const html = expose ? await exposed(contents[0].text) : contents[0].text;

  const frame = document.createElement("iframe");
  frame.sandbox.add("allow-scripts", "allow-same-origin", "allow-forms");
  frame.title = tool;
  frame.style.cssText = "border:0;width:480px;height:40px;display:block";
  document.body.append(frame);
  const into = /** @type {Window} */ (frame.contentWindow);

  const bridge = new AppBridge(
    null,
    { name: "corten smoke host", version: "1" },
    { openLinks: {}, serverTools: {}, logging: {} },
    { hostContext: { theme: "dark", toolInfo: { tool: info } } },
  );
  bridge.onsandboxready = () => void bridge.sendSandboxResourceReady({ html });
  bridge.oninitialized = async () => {
    seen.initialized = true;
    await bridge.sendToolInput({ arguments: args });
    await bridge.sendToolResult(await ask("tools/call", { name: tool, arguments: args }));
  };
  bridge.oncalltool = async (call) => {
    seen.calls.push(call.name);
    // A call that is never answered, for the view to cancel.
    if (/** @type {any} */ (call.arguments)?.id === "hang") return new Promise(() => {});
    return ask("tools/call", call);
  };
  addEventListener("message", (event) => {
    if (event.source === into && event.data?.method === "notifications/cancelled") seen.cancelled.push(event.data.params?.requestId);
  });
  /** @type {any} */ (window).__bridge = bridge;
  bridge.onopenlink = async ({ url }) => {
    seen.links.push(url);
    return {};
  };
  bridge.onsizechange = ({ height }) => {
    if (height === undefined) return;
    seen.heights.push(height);
    frame.style.height = `${height}px`;
  };
  /** @type {any} */ (window).__teardown = async () => {
    await bridge.teardownResource({});
    seen.torndown = true;
  };
  await bridge.connect(new PostMessageTransport(into, into));
  frame.src = sandbox;
} catch (error) {
  seen.errors.push(String(error));
}

/** `html` with its module script also setting `globalThis.__view`, and the policy's hash for it. @param {string} html */
async function exposed(html) {
  const open = '<script type="module">';
  const start = html.indexOf(open) + open.length;
  const end = html.indexOf("</script>", start);
  const old = html.slice(start, end);
  const now = `${old}\nglobalThis.__view = __corten;`;
  const hash = async (/** @type {string} */ text) =>
    `sha256-${btoa(String.fromCharCode(...new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text)))))}`;
  return html.slice(0, start).replace(await hash(old), await hash(now)) + now + html.slice(end);
}
