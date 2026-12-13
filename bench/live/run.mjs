import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { runRound } from "./parity.mjs";
export async function run(args) { return runRound("live-delivery", args); }
if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  if (!await run(process.argv.slice(2))) process.exitCode = 1;
}
