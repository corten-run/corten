// @ts-check
// The sandbox proxy of the MCP Apps check (mcp-apps.mjs serves it at its own origin, under the
// spec's default policy): the outer of the spec's two frames. It writes the view's document into
// an inner frame when the host sends it (as `srcdoc` when its address asks, `?srcdoc`), and passes
// every other message between the two.
const inner = document.createElement("iframe");
inner.sandbox.add("allow-scripts", "allow-same-origin", "allow-forms");
inner.style.cssText = "border:0;width:100%;height:100%;display:block";
document.body.append(inner);
const view = /** @type {Window} */ (inner.contentWindow);
const srcdoc = new URLSearchParams(location.search).has("srcdoc");
/** @type {string[]} */
const refused = [];
/** @type {any} */ (window).__refused = refused;

addEventListener("message", (event) => {
  const message = event.data;
  if (event.source === window.parent) {
    if (message?.method === "ui/notifications/sandbox-resource-ready" && srcdoc) {
      inner.srcdoc = message.params.html;
    } else if (message?.method === "ui/notifications/sandbox-resource-ready") {
      const doc = /** @type {Document} */ (inner.contentDocument);
      doc.open();
      // What either policy refused in the view, for the smoke to read.
      doc.addEventListener("securitypolicyviolation", (e) => refused.push(`${e.violatedDirective}: ${e.blockedURI} ${e.sample}`));
      doc.write(message.params.html);
      doc.close();
    } else {
      view.postMessage(message, "*");
    }
  } else if (event.source === view) {
    window.parent.postMessage(message, "*");
  }
});
window.parent.postMessage({ jsonrpc: "2.0", method: "ui/notifications/sandbox-proxy-ready", params: {} }, "*");
