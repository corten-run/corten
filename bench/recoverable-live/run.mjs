// Six pass/fail recovery journeys per app in Chromium (README.md).
// Usage: node bench/recoverable-live/run.mjs <round>
import { fileURLToPath } from "node:url";
import { runLiveAdapters } from "../live/parity.mjs";

const [round, ...rest] = process.argv.slice(2);
if (!/^[\w-]+$/.test(round ?? "") || rest.length) throw new Error("name the round: node bench/recoverable-live/run.mjs <round>");
const out = fileURLToPath(new URL(`results/${round}`, import.meta.url));
if (!await runLiveAdapters({ group: "recoverable-live", out })) process.exitCode = 1;
