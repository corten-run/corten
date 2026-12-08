// Mechanical docs generation only; never writes evidence or runs a benchmark.
import { readFileSync, writeFileSync } from "node:fs";
import { posix } from "node:path";
import { pathToFileURL } from "node:url";
import { markdown } from "./plan.mjs";
import { retainedFamilies, standaloneDiagnostics } from "./registry.mjs";

function replaceTable(doc, name, table) {
  const start = `<!-- ${name}:start -->\n`, end = `<!-- ${name}:end -->`;
  const at = doc.indexOf(start), to = doc.indexOf(end);
  if (at < 0 || to < at || doc.indexOf(start, at + 1) !== -1 || doc.indexOf(end, to + 1) !== -1) {
    throw new Error(`${name} table markers missing or duplicate`);
  }
  return `${doc.slice(0, at + start.length)}${table}\n${doc.slice(to)}`;
}

function evidenceTable() {
  const row = ({ id, entry }, scope) =>
    `| \`${id}\` | ${entry ? `[${posix.basename(entry)}](${posix.relative("bench/workloads", entry)})` : "None"} | ${scope} |`;
  return ["| Evidence family | Registry entry | Scope |", "|---|---|---|",
    ...retainedFamilies.map((family) => row(family, family.status === "not-implemented" ? "Not implemented in grouped runs"
      : family.scope === "corten-only" ? "Corten-only diagnostic" : "Retained suite")),
    ...standaloneDiagnostics.map((diagnostic) => row(diagnostic, "Standalone; not part of grouped runs")),
  ].join("\n");
}

export function documentedCoverage(doc) {
  return replaceTable(replaceTable(doc, "groups", markdown()), "retained", evidenceTable());
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const file = new URL("README.md", import.meta.url);
  writeFileSync(file, documentedCoverage(readFileSync(file, "utf8")));
}
