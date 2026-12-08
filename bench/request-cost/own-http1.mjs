// The build record from build.sh, the probe's refusal line and the answer capture's mode record.
import { createHash } from "node:crypto";
import { existsSync, readFileSync } from "node:fs";

/** Bind an ordinary answer's exact saved bytes to the collection mode. @param {boolean} native @param {Buffer | string} bytes */
export function answerConnection(native, bytes) {
  return `${native ? "native" : "historical"} ${createHash("sha256").update(bytes).digest("hex")}\n`;
}

export const REFUSAL = "NO own_http1: this probe was built without the own-http1 feature, as against a Corten that has no App::own_http1";

/** @param {string} path */
export function builtWithoutOwnHttp1(path) {
  return existsSync(path) && readFileSync(path, "utf8") === "without\n";
}

/** @param {string} path */
export function builtNativeOnly(path) {
  try {
    return readFileSync(path, "utf8") === "native\n";
  } catch (error) {
    if (/** @type {NodeJS.ErrnoException} */ (error).code === "ENOENT") return false;
    throw error;
  }
}
