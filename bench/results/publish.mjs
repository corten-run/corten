// Publish compact, human-readable results from bench/remote.mjs's downloaded output.
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { gunzipSync } from "node:zlib";

const here = dirname(fileURLToPath(import.meta.url));
const groups = {
  "catalog-page": "Lean HTML rendering from memory and an HTTP upstream",
  "localized-marketplace": "Localized HTML and neutral JSON under production load",
  "hardening": "Bounded HTTP resilience, directly and through a deployed edge",
  "json-api": "JSON API throughput, request latency, and server cost",
  "mixed-production": "Mixed production journeys and steady operation rates",
  "fullstack-browser": "Native Marketplace journeys across browser profiles",
  "client-heavy": "Mounting and updating interactive browser screens",
  "live-delivery": "Delivery and slow-reader behavior with bounded browser fan-out",
  "recoverable-live": "Reconnect, replay, and snapshot recovery plus bounded fan-out",
};
const native = { "catalog-page": "catalog", "localized-marketplace": "marketplace", "json-api": "json-api" };
const read = (dir, name) => JSON.parse(readFileSync(join(dir, name), "utf8"));
const readGzip = (dir, name) => JSON.parse(gunzipSync(readFileSync(join(dir, name))));
const id = (value) => typeof value === "string" && /^[a-z0-9]+(?:-[a-z0-9]+)*$/.test(value);
const requireThat = (ok, label) => { if (!ok) throw new Error(label); };
const maybe = (dir, name) => existsSync(join(dir, name)) ? read(dir, name) : null;
const count = (list, predicate) => list.filter(predicate).length;
const number = (n, divisor = 1) => Number.isFinite(n) ? (n / divisor).toFixed(1) : "—";
const range = (values) => {
  if (!values.length || !values.every(Number.isFinite)) return "—";
  if (values.length === 1) return number(values[0]);
  const sorted = [...values].sort((a, b) => a - b), middle = Math.floor(sorted.length / 2);
  const median = sorted.length % 2 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
  return number(median) + " [" + number(sorted[0]) + "–" + number(sorted.at(-1)) + "]";
};
const table = (columns, rows) => [
  "| " + columns.join(" | ") + " |",
  "|" + columns.map(() => "---").join("|") + "|",
  ...rows.map((row) => "| " + row.join(" | ") + " |"),
].join("\n");
const code = (value) => "`" + value + "`";
const header = ({ group, commit, size, region, startedAt, exitCode }) =>
  "# " + group + "\n\nMeasured commit: " + code(commit) + "\n\nHost: " + code(size) + " (" + region
  + ")\n\nStarted (UTC): " + startedAt + "\n\nRunner exit: " + exitCode + "\n\n";
const finish = (text) => text.split(/\r?\n/).map((line) => line.trimEnd()).join("\n").trimEnd() + "\n";
// These labels are public explanations, not arbitrary exception text from the capture.
const browserReasons = {
  "Document resource proof unavailable": "Document resource proof unavailable.",
  "A destroyed realm cannot supply a fresh retired-DOM observation; no zero counts or successful event probe are invented":
    "The destroyed realm could not supply a fresh retired-DOM observation.",
  "initial: Failed or unfinished browser requests recorded": "Failed or unfinished requests at initial navigation.",
};

function browser(summary) {
  const rows = Object.entries(summary.cells).map(([app, cells]) => {
    const captured = count(cells, (c) => c.outcome === "captured");
    const unsupported = count(cells, (c) => c.outcome === "unsupported");
    const failed = count(cells, (c) => c.outcome === "failed");
    return { app, captured, unsupported, failed, other: cells.length - captured - unsupported - failed,
      total: cells.length, passed: cells.length > 0 && cells.every((c) => c.outcome === "captured" && c.qualificationPassed),
      findings: cells.filter((c) => c.outcome !== "captured" || !c.qualificationPassed)
        .map(({ case: key, outcome, reason }) => ({ key, outcome, finding: browserReasons[reason] ?? null })) };
  });
  return { complete: summary.complete, qualificationPassed: summary.qualificationPassed,
    browserVersion: /^\d+(\.\d+)+$/.test(summary.browser.version) ? summary.browser.version : null, rows };
}

function showBrowser({ complete, qualificationPassed, browserVersion, rows }) {
  const sum = (key) => rows.reduce((n, r) => n + r[key], 0);
  const findings = rows.flatMap(({ app, findings }) => findings.map((c) =>
    "- " + code(app) + " / " + code(c.key) + ": " + c.outcome + (c.finding ? ". " + c.finding : ".")));
  return "Chromium" + (browserVersion ? " " + browserVersion : "") + ". "
    + sum("captured") + "/" + sum("total") + " captured, " + sum("unsupported") + " unsupported, "
    + sum("failed") + " failed, " + sum("other") + " other/not run. "
    + (qualificationPassed ? "The run passed its recorded qualification." : "The run did not qualify.")
    + (complete ? "" : " The run is incomplete.")
    + "\n\nCoverage across all selected cases. The summary records outcomes, not a comparable timing aggregate.\n\n"
    + table(["Adapter", "Result", "Captured", "Unsupported", "Failed", "Other"],
      rows.map((r) => [r.app, r.failed ? "Fail" : r.passed ? "Pass" : "Incomplete",
        r.captured + "/" + r.total, r.unsupported, r.failed, r.other]))
    + (findings.length ? "\n\n## Functional findings\n\n" + findings.join("\n") : "");
}

function client(summary) {
  requireThat(summary.schema === "client-heavy-native/v4", "expected the Client Heavy comparison profile");
  const { rowCount, largeRowCount } = summary.effectiveWorkload;
  return { rowCount, largeRowCount, rankingEligible: summary.collection.rankingEligible, readyForLoad: summary.readyForLoad,
    rows: summary.selectedApps.map((app) => {
      const { outcome, measurements } = summary.cells[app];
      return { app, outcome, samples: measurements.map(({ readyMs, actions, oracle }) => ({
        passed: oracle?.functionalPassed === true, readyMs,
        createMs: actions?.find(({ kind }) => kind === "create-large")?.elapsedMs ?? null,
      })) };
    }) };
}

function showClient({ rowCount, largeRowCount, rankingEligible, readyForLoad, rows }) {
  return "Comparison profile: " + code("client-heavy-comparison-v1")
    + " (" + rowCount + " initial rows; " + largeRowCount + "-row create). Exit 2 is the normal diagnostic exit here."
    + " Figures are median [min–max] of the recorded passing"
    + " samples. Mount-ready and action elapsed time are browser-observed; the bracket is a spread, not a confidence interval."
    + (rankingEligible ? "" : " The saved result does not establish ranking eligibility.")
    + (readyForLoad ? "" : " The saved result is not ready for load.") + "\n\n"
    + table(["Adapter", "Functional result", "Passing samples", "Mount-ready (ms)", "Create " + largeRowCount + " rows (ms)"],
      rows.map(({ app, outcome, samples }) => {
        const passed = samples.filter((p) => p.passed);
        return [app, outcome, passed.length + "/" + samples.length, range(passed.map((p) => p.readyMs)), range(passed.map((p) => p.createMs))];
      }));
}

function live(dir, meta) {
  const coverage = read(dir, "coverage.json");
  requireThat(coverage.group === meta.group, "Live coverage group mismatch");
  const checked = (app, file) => {
    requireThat(id(app) && basename(file) === file && file.startsWith(app + "-"), "invalid Live artifact name");
    const saved = readGzip(dir, file);
    requireThat(saved.app === app && saved.group === meta.group && saved.provenance.commit === meta.commit, "Live artifact identity mismatch");
    return saved;
  };
  return { readyForLoad: coverage.readyForLoad, rows: coverage.cells.map(({ app, parity, measurement, reason }) => {
    requireThat(id(app), "invalid Live adapter");
    const index = maybe(dir, app + "-measurements.json");
    const profile = index?.profile;
    const levels = (profile?.clients ?? [1, 2, 4]).map((clients) => {
      const file = app + "-fanout-" + clients + ".json.gz";
      if (!index?.files.some((entry) => entry.file === file)) return { clients, outcome: "not recorded" };
      const saved = checked(app, file);
      const { deliveredEffects, visibleLatencyP95Ms, serverCpuUs, serverMemoryCurrentBytes } = saved.summary ?? {};
      return { clients, outcome: Number.isFinite(visibleLatencyP95Ms) ? "measured" : "failed",
        deliveredEffects, expectedEffects: profile.eventCount * clients, visibleLatencyP95Ms, serverCpuUs, serverMemoryCurrentBytes };
    });
    let disconnectMs;
    if (meta.group === "recoverable-live" && parity === "passed") {
      const file = app + "-disconnect.json.gz";
      disconnectMs = existsSync(join(dir, file)) ? checked(app, file).summary?.recoveryMs ?? [] : [];
    }
    const journeys = /^(\d+\/\d+) bounded native browser journeys passed/.exec(reason)?.[1];
    return { app, parity, measurement, journeys, levels, disconnectMs };
  }) };
}

function showLive({ readyForLoad, rows }, group) {
  const recovery = group === "recoverable-live";
  const clients = [...new Set(rows.flatMap((r) => r.levels.map((l) => l.clients)))].sort((a, b) => a - b);
  const fanout = (levels, n) => levels.find((l) => l.clients === n) ?? { outcome: "not recorded" };
  const highest = clients.at(-1);
  return "One repeat per fan-out level. p95 is the latency from publication start to the browser's"
    + " paint opportunity. CPU is whole-container time during the highest fan-out level; current memory"
    + " is the recorded container sample, not peak. These are not saturation measurements."
    + (readyForLoad ? " The selected group completed its recorded parity and measurement gates."
      : " The selected group did not complete all parity and measurement gates.")
    + (recovery ? " Disconnect recovery is a separate functional journey (median [min–max] of its recorded intervals)." : "")
    + "\n\n" + table(["Adapter", "Parity (journeys)", "Measurements", ...clients.map((n) => "p95 ms (" + n + (n === 1 ? " client)" : " clients)")),
      "Effects (" + highest + " clients)", "CPU ms", "Current MiB", ...(recovery ? ["Disconnect recovery ms"] : [])],
    rows.map(({ app, parity, measurement, journeys, levels, disconnectMs }) => {
      const high = fanout(levels, highest);
      return [app, parity + (journeys ? " (" + journeys + ")" : ""), measurement,
        ...clients.map((n) => { const level = fanout(levels, n); return level.outcome === "measured" ? number(level.visibleLatencyP95Ms) : level.outcome; }),
        high.deliveredEffects === undefined ? "—" : high.deliveredEffects + "/" + high.expectedEffects,
        number(high.serverCpuUs, 1000), number(high.serverMemoryCurrentBytes, 2 ** 20),
        ...(recovery ? [range(disconnectMs ?? [])] : [])];
    }));
}

function hardening(s) {
  return { groupReady: s.groupReady, rows: s.nativeGroup.map(({ app, cells, observed, productionQualification, missingProductionFeatures }) =>
    ({ app, cells, observed, productionQualification, missingProductionFeatures })) };
}

function mixed(s) {
  requireThat(Number.isSafeInteger(s.options?.passes) && s.options.passes > 0, "missing Mixed planned pass count");
  return { functionalPassed: s.functionalPassed, planned: s.options.passes, comparisonEligible: s.timing?.comparisonEligible === true,
    rows: Object.entries(s.apps).filter(([, entry]) => entry.selected).map(([app, entry]) => ({
      app, passed: count(entry.cells, (c) => c.passed), total: entry.cells.length,
      timing: ["fixture", "api"].map((source) => {
        const passes = s.timing?.cells[app]?.[source]?.passes ?? [];
        return { rates: passes.filter((p) => p.outcome === "measured")
          .map((p) => p.metrics.achievedPrimaryOperationsPerSecond) };
      }),
    })) };
}

const summarize = {
  "fullstack-browser": browser, "client-heavy": client, hardening, "mixed-production": mixed,
};
const render = {
  "fullstack-browser": showBrowser, "client-heavy": showClient,
  "live-delivery": showLive, "recoverable-live": showLive,
  "hardening": (s) => (s.groupReady ? "The recorded matrix completed." : "The recorded matrix did not complete.")
    + " These are bounded functional observations, not throughput or a stress ranking.\n\n"
    + table(["Adapter", "Observed cells", "Production result", "Missing production features"],
      s.rows.map((r) => [r.app, r.observed + "/" + r.cells, r.productionQualification, r.missingProductionFeatures.join(", ") || "—"])),
  "mixed-production": (s) => (s.functionalPassed ? "The run passed the functional gate." : "The run did not pass the functional gate.")
    + (s.comparisonEligible ? "" : " It did not establish a steady-window comparison.")
    + " Rates are primary operations per second (median [min–max], with measured/planned pass counts).\n\n"
    + table(["Adapter", "Functional checks", "Fixture ops/s", "HTTP-upstream ops/s"],
      s.rows.map((r) => [r.app, (r.passed === r.total && r.total ? "Pass: " : "Fail/incomplete: ") + r.passed + "/" + r.total,
        ...r.timing.map(({ rates }) => range(rates) + " (" + rates.length + "/" + s.planned + ")")])),
};

// Keep the native renderer's table cells, headings and fixed-scope notes, not its
// free-form warnings, exception text or Markdown links. Store rows for offline rendering.
function nativeTables(markdown) {
  const blocks = [];
  let current = null;
  const safe = (line) => !/[<>@\\]/.test(line) && !/(?:\]\(|:\/\/|[A-Za-z]:[\/])/.test(line);
  for (const raw of markdown.split(/\r?\n/)) {
    const line = raw.trim();
    if (line.startsWith("|") && line.endsWith("|")) {
      if (!current) { current = []; blocks.push({ table: current }); }
      const cells = line.slice(1, -1).split("|").map((c) => c.trim());
      requireThat(cells.every(safe), "native table contains text unsuitable for publication");
      if (!cells.every((c) => /^:?-{3,}:?$/.test(c))) current.push(cells);
      continue;
    }
    current = null;
    const heading = /^(#{2,4}) (.+)$/.exec(line);
    if (heading && safe(heading[2]) && !["Failures", "Limits"].includes(heading[2])) {
      blocks.push({ heading: heading[2], level: heading[1].length });
    } else if (safe(line) && (/^\*\*(COMPLETE|INCOMPLETE|FAILED|PRELIMINARY)/.test(line)
      || ["Group:", "Per phase:", "Requested passes:", "Timing targets:", "First catalog workload results,",
        "Each cell ", "Every number is ", "Timed page requests ", "Pages cover ", "Fixed load asks ",
        "Native JSON only:", "Throughput is ", "Outcomes:", "App stopped:", "App outcome:",
        "App outcome in warmup (not measured):", "A stage marked ", "Observed load/request outcomes,",
        "Observed request/offer extent ", "Median and [minimum", "CPU efficiency is ",
        "CPU is whole-container cgroup usage.", "Warning: Short", "Warning: CPU quotas", "Feature contract:",
      ].some((prefix) => line.startsWith(prefix)))) {
      blocks.push({ note: line });
    }
  }
  requireThat(blocks.some((b) => b.table?.length > 1), "native report has no comparison rows");
  return blocks;
}

function showNative(blocks) {
  return blocks.map((b) => b.heading ? "#".repeat(b.level) + " " + b.heading
      : b.table ? table(b.table[0], b.table.slice(1)) : b.note).join("\n\n");
}

function reportSource(group, dir, meta, fromRemote) {
  if (!fromRemote) return read(dir, "summary.json");
  if (group === "live-delivery" || group === "recoverable-live") return live(dir, meta);
  const file = group === "client-heavy" ? "result.json" : "summary.json";
  const saved = read(dir, file);
  const measured = saved.code?.commit ?? saved.commit ?? saved.provenance?.commit;
  requireThat(group === "hardening" ? measured === undefined || measured === meta.commit : measured === meta.commit,
    "summary and runner commits differ");
  if (summarize[group]) return summarize[group](saved);
  // Run each native reporter against the downloaded files; never reuse a possibly stale report.md.
  const markdown = execFileSync(process.execPath, [realpathSync(join(here, "..", native[group], "report.mjs")), join(dir, file),
    ...(group === "catalog-page" ? ["--commit", meta.commit] : [])],
  { encoding: "utf8", cwd: join(here, "../.."), maxBuffer: 1024 * 1024 });
  return nativeTables(markdown);
}

function publish(group, input) {
  const dir = resolve(input), output = join(here, group);
  const fromRemote = existsSync(join(dir, "remote.json"));
  requireThat(fromRemote || dir === output, "use the downloaded run directory (containing remote.json) or the published group directory");
  const { group: recordedGroup, commit, size, region, startedAt, exitCode } = read(dir, fromRemote ? "remote.json" : "run.json");
  requireThat(recordedGroup === group && /^[a-f0-9]{40}$/.test(commit) && id(size) && id(region)
    && /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(\.\d+)?Z$/.test(startedAt)
    && Number.isInteger(exitCode), "invalid or incomplete run metadata");
  const meta = { group, commit, size, region, startedAt, exitCode };
  const source = reportSource(group, fromRemote ? join(dir, "results") : dir, meta, fromRemote);
  const body = native[group] ? showNative(source) : render[group](source, group);
  const data = JSON.stringify(source, null, 2) + "\n";
  const report = finish(header(meta) + body);
  requireThat(Buffer.byteLength(data) <= 256 * 1024 && Buffer.byteLength(report) <= 256 * 1024, "compact publication exceeds the per-file benchmark size limit");
  const index = nextIndex(meta);
  mkdirSync(output, { recursive: true });
  writeFileSync(join(output, "summary.json"), data);
  writeFileSync(join(output, "run.json"), JSON.stringify(meta, null, 2) + "\n");
  writeFileSync(join(output, "commit.txt"), commit + "\n");
  writeFileSync(join(output, "report.md"), report);
  writeFileSync(join(here, "README.md"), index);
}

function nextIndex(current) {
  const text = readFileSync(join(here, "README.md"), "utf8");
  const section = /(?<=<!-- Group index -->)[\s\S]*?(?=<!-- End group index -->)/;
  requireThat(section.test(text), "missing generated index markers");
  const rows = Object.entries(groups).map(([group, description]) => {
    const run = group === current.group ? current : maybe(join(here, group), "run.json");
    return [group, description, run ? code(run.commit.slice(0, 12)) : "Pending", run?.startedAt.slice(0, 10) ?? "—",
      "[" + (run ? "Report" : "Pending") + "](" + group + "/report.md)"];
  });
  return text.replace(section, "\n\n" + table(["Group", "What it measures", "Measured commit", "Date (UTC)", "Result"], rows) + "\n\n");
}

try {
  const [group, input, ...extra] = process.argv.slice(2);
  requireThat(Object.hasOwn(groups, group) && !extra.length, "usage: node bench/results/publish.mjs <group> [remote-run-directory]");
  publish(group, input ?? join(here, group));
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
