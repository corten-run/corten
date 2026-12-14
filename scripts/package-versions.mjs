import { readFileSync } from "node:fs";

// Cargo has already expanded workspace inheritance. Use the real package name, even
// where the manifest renames a dependency (corten-run as corten).
export function mismatches({ packages }) {
  const published = new Map(packages
    .filter(({ publish }) => publish?.length !== 0)
    .map((pkg) => [pkg.name, pkg]));
  if (published.size === 0) throw new Error("Cargo metadata has no publishable workspace packages");
  return [...published.values()].flatMap(({ name, dependencies }) => dependencies.flatMap((dependency) => {
    const sibling = published.get(dependency.name);
    if (!sibling || dependency.req === `=${sibling.version}`) return [];
    return [`${name} requires ${dependency.name} ${dependency.req}; expected =${sibling.version}`];
  }));
}

if (import.meta.main) {
  const problems = mismatches(JSON.parse(readFileSync(0, "utf8")));
  for (const problem of problems) console.error(problem);
  if (problems.length) process.exitCode = 1;
}
