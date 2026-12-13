// profile.mjs <kit checkout> <probe> <case> <windows> <directory>: counts a case the way count.mjs
// does (one request a connection for close) and keeps each window's callgrind files under
// <directory>/run-*/ (callgrind.1-* is the warm-up dump, callgrind.2-* the counted one).
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
const [kit, binary, name, windows, directory] = process.argv.slice(2);
const { counted } = await import(pathToFileURL(join(kit, "bench/request-cost/probe.mjs")).href);
const { instructions } = await import(pathToFileURL(join(kit, "bench/request-cost/allocations.mjs")).href);
const { selectConnection } = await import(pathToFileURL(join(kit, "bench/request-cost/requests.mjs")).href);
selectConnection(process.env.REQUEST_COST_NATIVE === "1");
mkdirSync(directory, { recursive: true });
for (let window = 0; window < Number(windows); window += 1) {
  const result = await counted(binary, name, { cpu: "3", port: 8080, depth: 1, scratch: directory, strict: false });
  console.log(JSON.stringify({ case: name, window, serving: instructions(result.profile), others: result.otherProfiles.map(instructions) }));
}
