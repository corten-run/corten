import { isUtf8 } from "node:buffer";

export class Refusal extends Error {}

// Only for the kit's text records. Response headers and bodies are raw bytes.
export function decodeRecord(file, bytes) {
  if (!isUtf8(bytes) || bytes.includes(0) || bytes.subarray(0, 3).equals(Buffer.from("\uFEFF"))) throw new Refusal(`${file}: expected UTF-8 without a BOM or NUL`);
  return bytes.toString("utf8");
}

// Scan only object boundaries and complete strings. JSON.parse decodes the
// names (including escapes) and still owns the grammar and all values.
export function parseRecord(text, file) {
  const objects = [];
  for (const [token, quoted, colon] of text.matchAll(/("(?:[^"\\]|\\.)*")\s*(:)?|[{}]/gs)) {
    if (token === "{") objects.push(new Set());
    else if (token === "}") objects.pop();
    else if (colon && objects.length) {
      const keys = objects.at(-1), key = JSON.parse(quoted);
      if (keys.has(key)) throw new Refusal(`${file}: duplicate JSON key`);
      keys.add(key);
    }
  }
  return JSON.parse(text);
}
