import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { isDeepStrictEqual } from "node:util";
import { evidenceEpochMs, sha256 } from "./contract.mjs";
import { readStore } from "./journey.mjs";
import { observedContext, closeObservedContext } from "./observe.mjs";
import { expectedMutationBaseline, fallbackProbeKinds, leptosActionPath, leptosActionProbeBody, leptosActionProbeKinds, mutationProbeInput } from "./navigation.mjs";
const actionHeaders = { accept: "application/json", "content-type": "application/x-www-form-urlencoded" };

export function missingAction(action, itemId) {
  const match = /^(\/marketplace\/(?:en-US|fr-FR|de-DE)\/|\/api\/marketplace\/)(item_[1-9]\d*)$/.exec(action);
  assert.ok(match && match[2] === itemId, "native missing-record POST endpoint not discoverable");
  return match[1] + "item_missing";
}

// These are actual HTTP rejection probes, with native CSRF fields in memory and
// the browser's API cookie jar. They do not claim to test browser SameSite policy.
export async function mutationProbes({ app, browser, context, page, base, profile, readback, observation = null }) {
  const evidence = { observer: randomUUID(), via: "same-cookie-native-http", before: null, otherContext: null, attempts: [], failures: [] };
  let other;
  try {
    const form = page.locator(".marketplace__alert form");
    const enhanced = app === "leptos" && profile.js;
    const native = await form.evaluate((f) => ({ action: new URL(f.action).pathname, method: f.method.toUpperCase(),
      actionOrigin: new URL(f.action).origin, leptosAction: f.getAttribute("data-leptos-alert-action"),
      csrf: document.querySelector('meta[name="csrf-token"]')?.content ?? null,
      fields: [...new FormData(f)].filter(([, value]) => typeof value === "string") }));
    assert.equal(native.method, "POST");
    const input = mutationProbeInput(profile), fields = { ...Object.fromEntries(native.fields), ...input };
    evidence.before = await readStore(base, readback, context.request, observation, "mutation-baseline", enhanced);
    assert.equal(evidence.before.outcome, "read", "independent readback required for mutation probes");
    if (enhanced || (app === "nuxt" && profile.js)) {
      assert.ok(isDeepStrictEqual(evidence.before.alerts, expectedMutationBaseline(profile)), "Mutation baseline differs from independently observed accepted store");
    }
    other = await observedContext(browser, { javaScriptEnabled: false, serviceWorkers: "block" }, observation, "mutation-other");
    evidence.otherContext = { before: await readStore(base, readback, other.request, observation, "other-initial"), after: null };
    assert.deepEqual(evidence.otherContext.before.alerts, [], "a separate native session starts nonempty");
    const specs = [
      { kind: fallbackProbeKinds[0], path: native.action, headers: { origin: "https://attacker.invalid" }, statuses: [400, 403, 419, 422] },
      { kind: fallbackProbeKinds[1], path: native.action, headers: { origin: base, "sec-fetch-site": "cross-site" }, statuses: [400, 403, 419, 422] },
      { kind: fallbackProbeKinds[2], path: missingAction(native.action, profile.steps.at(-1).itemId), headers: { origin: base }, statuses: [404] },
    ];
    if (enhanced) {
      if (native.leptosAction !== leptosActionPath || native.actionOrigin !== base
        || fields.tag !== profile.locale || fields.item_id !== profile.steps.at(-1).itemId) {
        evidence.failures.push("Exact Leptos server-action probe destination or input unavailable");
      } else {
        const body = leptosActionProbeBody(profile, input);
        // Both probes send the accepted server-function codec. Unlike the HTML
        // fallback, a parse or validation error is not the guard's 403.
        specs.push(...leptosActionProbeKinds.map((kind, i) => ({ kind, path: leptosActionPath, data: body, statuses: [403],
          headers: { ...actionHeaders, ...specs[i].headers } })));
      }
    }
    for (const spec of specs) {
      const row = { kind: spec.kind, path: spec.path, method: "POST", input: { ...input }, status: null, readback: null, failure: null,
        ...(spec.data !== undefined ? { payloadSha256: sha256(spec.data) } : {}) };
      evidence.attempts.push(row);
      try {
        const body = spec.data === undefined ? { form: fields } : { data: spec.data };
        const startedAt = spec.data === undefined ? null : evidenceEpochMs();
        const response = await context.request.post(base + spec.path, { ...body, headers: { ...spec.headers, ...(native.csrf ? { "x-csrf-token": native.csrf } : {}) }, maxRedirects: 0, timeout: 15000 });
        row.status = response.status(); await response.body();
        if (startedAt !== null) row.response = { startedAt, finishedAt: evidenceEpochMs() };
        // Read even if the rejection status is wrong, so a mutated store survives
        // in the evidence rather than being hidden behind the status assertion.
        row.readback = await readStore(base, readback, context.request, observation, `rejection-${spec.kind}`, startedAt !== null);
        assert.deepEqual(row.readback.alerts, evidence.before.alerts, "rejected native POST mutated the store");
        assert.ok(spec.statuses.includes(row.status), `native ${spec.kind} returned HTTP ${row.status}`);
      } catch (e) { row.readback ??= e.readback ?? null; row.failure = e.message; evidence.failures.push(`${spec.kind}: ${e.message}`); }
    }
    evidence.otherContext.after = await readStore(base, readback, other.request, observation, "other-final");
    assert.deepEqual(evidence.otherContext.after.alerts, [], "native alert state crossed browser contexts");
  } catch (e) { evidence.failures.push(e.message); }
  finally { if (other) await closeObservedContext(browser, other, observation); }
  return evidence;
}
