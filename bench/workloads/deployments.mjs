import assert from "node:assert/strict";
import { createHash } from "node:crypto";

// Only JSON values are fingerprinted; reject values JSON.stringify would silently discard.
function canonical(value) {
  if (value === null || typeof value === "string" || typeof value === "boolean") return value;
  if (typeof value === "number") { assert.ok(Number.isFinite(value), "finite JSON number required"); return value; }
  if (Array.isArray(value)) return value.map(canonical);
  assert.ok(value && Object.getPrototypeOf(value) === Object.prototype, "plain JSON object required");
  return Object.fromEntries(Object.keys(value).sort().map((key) => [key, canonical(value[key])]));
}
export const deploymentSha256 = (value) => createHash("sha256").update(JSON.stringify(canonical(value))).digest("hex");
