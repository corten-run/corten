// Preloaded only in the JSON runner's two owned upstream containers. Request starts
// come from the original control body; finish is a server-side write completion,
// not a claim that the client received the response.
// In a fixed worker (upstream-workers.mjs) each process keeps its own count: the
// pool's coordinator sums them into the control body and resets them at its epoch
// barrier, so this module neither answers nor resets a control request there.
import cluster from "node:cluster";
import { channel } from "node:diagnostics_channel";

const fresh = () => ({ completed: {}, aborted: 0 });
let responses = fresh();
export const observedResponses = () => ({ completed: { ...responses.completed }, aborted: responses.aborted });
export const resetObservedResponses = () => { responses = fresh(); };
const pooled = cluster.isWorker;
channel("http.server.request.start").subscribe(({ request, response }) => {
  const path = request.url.split("?", 1)[0];
  if (path === "/__catalog/control" || path === "/__marketplace/control") {
    if (pooled) return;
    if (request.method === "GET") response.setHeader("X-Json-Bench-Responses", JSON.stringify(responses));
    if (request.method === "POST") response.once("finish", () => { if (response.statusCode === 200) responses = fresh(); });
  } else if (request.method === "GET" && /^\/(?:catalog\/records\/record_|marketplace\/records\/item_)[1-9]\d*$/.test(path)) {
    // Filed under the epoch current when the request arrives. A pooled worker queues a request
    // that arrives during a control barrier and reads its record after the barrier, so a
    // reset in between leaves its read and its response in different epochs. That can only
    // make the sums disagree, which replay refuses; the runner resets only an idle upstream.
    const epoch = responses;
    response.once("finish", () => { const code = response.statusCode; epoch.completed[code] = (epoch.completed[code] ?? 0) + 1; });
    response.once("close", () => { if (!response.writableFinished) epoch.aborted++; });
  }
});
