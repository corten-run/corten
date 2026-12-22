// Publish compact, human-readable results from bench/remote.mjs's downloaded output.
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { basename, dirname, join, resolve, sep } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { gunzipSync } from "node:zlib";
import { isDeepStrictEqual } from "node:util";
import { allApps, catalogPeers, jsonPeers } from "../fullstack/inventory.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const repo = join(here, "../..");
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
const number = (n, divisor = 1, digits = 1) => Number.isFinite(n) ? (n / divisor).toFixed(digits) : "—";
const range = (values, digits = 1) => {
  const format = (value) => number(value, 1, digits);
  if (!values.length || !values.every(Number.isFinite)) return "—";
  if (values.length === 1) return format(values[0]);
  const sorted = [...values].sort((a, b) => a - b), middle = Math.floor(sorted.length / 2);
  const median = sorted.length % 2 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
  return format(median) + " [" + format(sorted[0]) + "–" + format(sorted.at(-1)) + "]";
};
const table = (columns, rows) => [
  "| " + columns.join(" | ") + " |",
  "|" + columns.map(() => "---").join("|") + "|",
  ...rows.map((row) => "| " + row.join(" | ") + " |"),
].join("\n");
const code = (value) => "`" + value + "`";
// Recognize model lines, not free-form host text, even after a plausible CPU name.
const cpuModels = [
  /^(?:Intel(?:\(R\))? )?Xeon(?:\(R\))? (?:(?:Platinum|Gold|Silver|Bronze|CPU) )?(?:E[357]-)?\d{4,5}[A-Z+]{0,3}(?: v\d)?(?: CPU)?(?: @ \d+\.\d+GHz)?$/i,
  /^AMD EPYC (?:\d[A-Z0-9]{3,5})(?: \d+-Core)?(?: Processor)?$/i,
  /^(?:ARM )?Neoverse-[A-Z]\d+$/i,
  /^Ampere Altra(?: Max)?(?: [QM]\d+-\d+)?$/i,
];
function publicModel(value) {
  if (typeof value !== "string" || value.length > 128) return "unknown";
  const model = value.trim().replace(/ +/g, " ");
  return cpuModels.some((pattern) => pattern.test(model)) ? model : "unknown";
}

function architecture(value) {
  if (value === "x64" || value === "x86_64") return "x86_64";
  if (value === "arm64" || value === "aarch64") return "aarch64";
  return "unknown";
}

function reconcile(first, second) {
  if (first === "unknown") return second;
  return second === "unknown" || first === second ? first : "unknown";
}

const header = ({ group, commit, size, region, cpuModel, architecture, startedAt, exitCode, metadataSource }) =>
  "# " + group + "\n\nMeasured commit: " + code(commit) + "\n\nHost: " + code(size) + " (" + region
  + "), CPU: " + code(cpuModel ?? "unknown") + ", architecture: " + code(architecture ?? "unknown")
  + "\n\nStarted (UTC): " + startedAt
  + (metadataSource === "manual"
    ? "\n\nReported runner exit: " + exitCode + "\n\nHost, start time and exit come from the manually reconstructed `remote.json`, not a launcher receipt.\n\n"
    : "\n\nRunner exit: " + exitCode + "\n\n");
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
        .map(({ case: key, outcome, reason }) => {
          requireThat(/^(?:fixture|api)-[a-z]{2}-[A-Z]{2}-(?:desktop|mobile)-(?:js|no-js)$/.test(key), "unrecognized Browser case name");
          return { key, outcome, finding: browserReasons[reason] ?? null };
        }) };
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

function guestTime(value) {
  if (typeof value !== "string") return NaN;
  const ms = Date.parse(value);
  return Number.isFinite(ms) && new Date(ms).toISOString() === value.replace(/(T\d\d:\d\d:\d\d)Z$/, "$1.000Z") ? ms : NaN;
}

function liveArchitecture(dir, run) {
  let plan;
  try { plan = read(dir, "plan.json"); }
  catch { return "unknown"; }
  if (plan?.group !== run.group || plan.commit !== run.commit) return "unknown";
  const start = guestTime(run.startedAt), end = guestTime(run.endedAt), planned = guestTime(plan.startedAt);
  // The guest shell records whole seconds; Live records milliseconds within that last second.
  const last = end + (typeof run.endedAt === "string" && !run.endedAt.includes(".") ? 999 : 0);
  return start <= planned && planned <= last ? architecture(plan.environment?.arch) : "unknown";
}

function livePass(dir, meta) {
  const coverage = read(dir, "coverage.json");
  requireThat(coverage.group === meta.group, "Live coverage group mismatch");
  const checked = (app, file) => {
    requireThat(id(app) && basename(file) === file && file.startsWith(app + "-"), "invalid Live artifact name");
    const saved = readGzip(dir, file);
    requireThat(saved.app === app && saved.group === meta.group && saved.provenance.commit === meta.commit, "Live artifact identity mismatch");
    return saved;
  };
  return coverage.cells.map(({ app, parity, measurement, reason }) => {
    requireThat(id(app), "invalid Live adapter");
    const index = maybe(dir, app + "-measurements.json");
    const profile = index?.profile;
    const levels = (profile?.clients ?? [1, 2, 4]).map((clients) => {
      const file = app + "-fanout-" + clients + ".json.gz";
      if (!index?.files.some((entry) => entry.file === file)) return { clients, outcome: "not recorded" };
      const { deliveredEffects, arrivalP50Ms, arrivalP95Ms, serverCpuUs, serverMemoryCurrentBytes } = checked(app, file).summary ?? {};
      return { clients, outcome: Number.isFinite(arrivalP50Ms) ? "measured" : "failed",
        deliveredEffects, expectedEffects: profile.eventCount * clients, arrivalP50Ms, arrivalP95Ms, serverCpuUs, serverMemoryCurrentBytes };
    });
    const journeys = /^(\d+\/\d+) bounded native browser journeys passed/.exec(reason)?.[1];
    return { app, parity, measurement, journeys, levels };
  });
}

function live(dir, meta) {
  const { group, readyForLoad, passes } = read(dir, "coverage.json");
  requireThat(group === meta.group, "Live coverage group mismatch");
  requireThat(Array.isArray(passes) && passes.length && passes.every((name, i) => name === "pass-" + (i + 1)), "invalid Live passes");
  const recorded = passes.map((name) => existsSync(join(dir, name, "coverage.json")) ? livePass(join(dir, name), meta) : []);
  const apps = [...new Set(recorded.flat().map(({ app }) => app))];
  return { readyForLoad, rows: apps.map((app) => ({ app, passes: recorded.map((rows) => {
    const { app: _, ...pass } = rows.find((row) => row.app === app) ?? { parity: "not-run", measurement: "not-run", levels: [] };
    return pass;
  }) })) };
}

// Where a framework gives its page no earlier hook than this, its arrival includes the work before it.
const lateArrivals = {
  phoenix: " Phoenix's is taken after LiveView has patched the page, so it reads high.",
  laravel: " Laravel's is taken after the page's follow-up request has rendered the update, so it reads high.",
};

function showLive({ readyForLoad, rows }, group) {
  const clients = [...new Set(rows.flatMap(({ passes }) => passes.flatMap(({ levels }) => levels.map((l) => l.clients))))].sort((a, b) => a - b);
  const highest = clients.at(-1);
  const planned = rows[0]?.passes.length ?? 0;
  const at = (n) => "(" + n + (n === 1 ? " client)" : " clients)");
  const journeys = (passes) => {
    const other = [...new Set(passes.map((p) => p.parity))].filter((state) => state !== "passed")
      .map((state) => state + " in " + count(passes, (p) => p.parity === state) + "/" + planned + " passes");
    return other.join(", ") || "passed (" + passes[0].journeys + ")";
  };
  const spread = (passes, n, value, digits) => {
    const levels = passes.map((p) => p.levels.find((l) => l.clients === n) ?? { outcome: "not recorded" });
    const measured = levels.filter((l) => l.outcome === "measured");
    if (!measured.length) return levels.some((l) => l.outcome === "failed") ? "failed" : "not recorded";
    return range(measured.map(value), digits) + (measured.length < planned ? " (" + measured.length + "/" + planned + ")" : "");
  };
  return planned + " passes, each with a fresh container and browser per app and a different app first. Figures are"
    + " median [min–max] over the passes that measured that level. One app is ahead of another only when their"
    + " ranges do not overlap. A range covers one run on one host, so compare runs only on the same CPU model."
    + "\n\nCPU is whole-container time divided by the updates delivered. Arrival is from the start of a publication"
    + " until its update reaches the subscriber's page, before the page draws it."
    + rows.map(({ app }) => lateArrivals[app] ?? "").join("")
    + " Current memory is a container sample, not a peak. " + code("summary.json") + " has every pass and level."
    + " These are not saturation measurements."
    + (readyForLoad ? " The selected group completed its recorded parity and measurement gates in every pass."
      : " The selected group did not complete all parity and measurement gates in every pass.")
    + (group === "recoverable-live" ? " The recovery journeys are pass/fail within their 10-second bound; how long each"
      + " app took is not compared, because the apps reconnect by different mechanisms." : "")
    + "\n\n" + table(["Adapter", "Parity (journeys)", "Measured passes", "CPU µs per update " + at(highest),
      ...clients.map((n) => "Arrival p50 ms " + at(n)), "Arrival p95 ms " + at(highest), "Current MiB " + at(highest)],
    rows.map(({ app, passes }) => [app, journeys(passes), count(passes, (p) => p.measurement === "complete") + "/" + planned,
      spread(passes, highest, (l) => l.serverCpuUs / l.deliveredEffects, 0),
      ...clients.map((n) => spread(passes, n, (l) => l.arrivalP50Ms)),
      spread(passes, highest, (l) => l.arrivalP95Ms),
      spread(passes, highest, (l) => l.serverMemoryCurrentBytes / 2 ** 20)]));
}

function hardening(s) {
  return { groupReady: s.groupReady, rows: s.nativeGroup.map(({ app, cells, observed, productionQualification, missingProductionFeatures }) =>
    {
      requireThat(Array.isArray(missingProductionFeatures) && missingProductionFeatures.every((f) => /^[a-z][A-Za-z0-9]{0,31}$/.test(f)),
        "unrecognized Hardening feature name");
      return { app, cells, observed, productionQualification, missingProductionFeatures };
    }) };
}

const mixedFindings = {
  cancel: ["mixed contract: upstream work leaked or unaccounted", "Cancellation: upstream work leaked or was unaccounted for"],
  deadline: ["expected deadline, got completed", "Expected a deadline response, got completion"],
};
const mixedCalibration = {
  measured: "",
  "calibration-or-window-rejected": "; calibration rejected",
  failed: "; calibration failed",
  "not-run": "; no calibration recorded",
};
const mixedRateRecorded = (outcome) => outcome === "measured" || outcome === "calibration-or-window-rejected";

function mixed(s) {
  requireThat(s.schema === "mixed-native-run/v1" && s.group === "mixed-production", "expected a Mixed Production summary");
  requireThat(typeof s.functionalPassed === "boolean", "invalid Mixed functional gate");
  requireThat(Number.isSafeInteger(s.options?.passes) && s.options.passes > 0, "missing Mixed planned pass count");
  return { functionalPassed: s.functionalPassed, planned: s.options.passes, comparisonEligible: s.timing?.comparisonEligible === true,
    unpinned: Object.values(s.timing?.cpus ?? {}).some(({ cpuset }) => cpuset === null),
    rows: Object.entries(s.apps).filter(([, entry]) => entry.selected).map(([app, entry]) => ({
      app, passed: count(entry.cells, (c) => c.passed === true), total: entry.cells.length,
      findings: Object.fromEntries(Object.entries(mixedFindings).map(([kind, [label]]) => [kind, (s.functionalFindings?.[app] ?? [])
        .filter(({ index, variant, reason }) => Number.isSafeInteger(index) && index >= 0 && variant === kind && reason === label)
        .map(({ index }) => index)])),
      timing: ["fixture", "api"].map((source) => {
        const cell = s.timing?.cells[app]?.[source];
        const windows = (cell?.passes ?? []).map(({ outcome, metrics }) => ({
          outcome, rate: metrics?.achievedPrimaryOperationsPerSecond ?? null,
        }));
        return { windows,
          calibration: cell?.calibration?.outcome ?? "not-run" };
      }),
    })) };
}

function showMixed(s, _group, { commit }) {
  const natural = (n) => Number.isSafeInteger(n) && n >= 0;
  requireThat(typeof s.functionalPassed === "boolean", "invalid Mixed functional gate");
  requireThat(natural(s.planned) && s.planned > 0, "invalid Mixed pass count");
  const fullyRecorded = count(s.rows, ({ timing }) => timing.every(({ windows }) =>
    count(windows, ({ outcome }) => mixedRateRecorded(outcome)) === s.planned));
  const showTiming = ({ windows, calibration }) => {
    requireThat(Array.isArray(windows) && windows.length <= s.planned && typeof calibration === "string"
      && Object.hasOwn(mixedCalibration, calibration), "invalid Mixed timing");
    for (const { outcome, rate } of windows) {
      requireThat(typeof outcome === "string" && Object.hasOwn(mixedCalibration, outcome), "invalid Mixed steady outcome");
      requireThat(mixedRateRecorded(outcome) ? Number.isFinite(rate) && rate >= 0 : rate === null, "invalid Mixed steady rate");
    }
    const rates = windows.filter(({ outcome }) => mixedRateRecorded(outcome)).map(({ rate }) => rate);
    const accepted = count(windows, ({ outcome }) => outcome === "measured");
    const failed = count(windows, ({ outcome }) => outcome === "failed");
    const notRun = count(windows, ({ outcome }) => outcome === "not-run");
    const missing = s.planned - windows.length;
    return range(rates, 3) + " (" + rates.length + "/" + s.planned + " recorded; " + accepted + " accepted"
      + (failed ? "; " + failed + " failed" : "") + (notRun ? "; " + notRun + " not run" : "")
      + (missing ? "; " + missing + " missing" : "") + ")"
      + mixedCalibration[calibration];
  };
  return (s.functionalPassed ? "The run passed the functional gate." : "The run did not pass the functional gate.")
    + " " + fullyRecorded + "/" + s.rows.length + " adapters recorded every steady window for both sources."
    + (s.comparisonEligible ? "" : " The run was not eligible for a throughput comparison.")
    + (s.unpinned ? " Not all CPU roles were explicitly pinned." : "")
    + "\n\nRates are attempted primary operations per second over elapsed time including drain, shown as median [min–max]"
    + " across all recorded steady windows, including rejected windows. Only windows marked measured by the runner count as accepted."
    + " Rates are diagnostic, not successful throughput or capacity. A dash means no rate was recorded.\n\n"
    + table(["Adapter", "Functional checks", "Functional findings", "Fixture ops/s", "HTTP-upstream ops/s"],
      s.rows.map(({ app, passed, total, findings, timing }) => {
        const indices = Object.keys(mixedFindings).flatMap((kind) => findings[kind]);
        requireThat(adapterIds.has(app) && natural(passed) && natural(total) && passed <= total && timing.length === 2
          && Object.keys(mixedFindings).every((kind) => Array.isArray(findings[kind])) && indices.every(natural)
          && new Set(indices).size === indices.length && indices.length <= total - passed, "invalid Mixed adapter result");
        const shown = Object.entries(mixedFindings).filter(([kind]) => findings[kind].length)
          .map(([kind, [, label]]) => label + " (cells " + findings[kind].join(", ") + ")");
        const other = total - passed - indices.length;
        if (other > 0) shown.push(other + " other failed or incomplete checks");
        return [app, (passed === total && total ? "Pass: " : "Fail/incomplete: ") + passed + "/" + total,
          shown.join("; ") || "—", ...timing.map(showTiming)];
      }))
    + (commit === "bff389aac85b7802a32d9fd033828418a448715d" && s.rows.some((r) => r.app === "corten" && r.findings.cancel.length)
      ? "\n\nCorten's cancellation finding: [#3085 Corten keeps a cancelled request's upstream call running after the client's FIN, where ASP.NET and Express cancel it](https://github.com/corten-run/corten/issues/3085)."
      : "");
}

const summarize = {
  "fullstack-browser": browser, "client-heavy": client, hardening, "mixed-production": mixed,
};
const render = {
  "fullstack-browser": showBrowser, "client-heavy": showClient,
  "live-delivery": showLive, "recoverable-live": showLive,
  "hardening": (s) => s.rows.reduce((n, r) => n + r.observed, 0) + "/" + s.rows.reduce((n, r) => n + r.cells, 0)
    + " cells observed. " + (s.groupReady ? "The recorded matrix passed its observation gates." : "The recorded matrix did not pass all observation gates.")
    + " These are bounded functional observations, not throughput or a stress ranking.\n\n"
    + table(["Adapter", "Observed cells", "Production result", "Missing production features"],
      s.rows.map((r) => [r.app, r.observed + "/" + r.cells, r.productionQualification, r.missingProductionFeatures.join(", ") || "—"])),
  "mixed-production": showMixed,
};

// Native reporters calculate the numbers. Keep only their public table fields,
// recognized scopes and outcome classes, never arbitrary Markdown prose.
const adapterIds = new Set(Object.keys({ ...allApps, ...catalogPeers, ...jsonPeers }));
const publicWords = new Set([...adapterIds,
  "app", "api", "load", "fixture", "fixture-page", "api-page", "fixture-json", "api-json", "fixed", "sat64", "sat256",
  "catalog-v1 / fixture", "catalog-v1 / api", "marketplace-v2 / fixture", "marketplace-v2 / api",
  "catalog-v1-fixture-neutral-json", "catalog-v1-api-neutral-json", "marketplace-v2-fixture-neutral-json", "marketplace-v2-api-neutral-json",
  "unpinned", "pending", "missing", "none", "unknown", "true", "false", "admitted", "excluded, not timed",
  "en-US", "de-DE", "fr-FR", "neutral JSON", "br", "gzip", "zstd", "deflate", "identity",
  "identity fallback (unmatched compression)", "unsupported", "not published", "Pass", "Fail", "Incomplete", "-", "—"]);
const nativeColumns = new Set(("CPU role|Quota, cores|Logical CPU pinning|Framework|Memory page req/s|HTTP page req/s|Memory JSON req/s|HTTP JSON req/s|" +
  "Memory page successful req/s|HTTP page successful req/s|App|Profile|Phase|Passed / failed / requested passes|Successful req/s median [min, max]|" +
  "Attempted req/s median [min, max]|Failed requests median [min, max]|Drops median [min, max]|Source / response|Requests/CPU-second|" +
  "Attempted requests/CPU-second|Peak MiB|Sampled CPU %|p95 ms|req/s range|Successful req/s range|Payload / source|Functional|Native audit|Verified passes|Failed requests (all loads)|" +
  "req/s|req/CPU-s|App CPU %|Upstream CPU %|Case|Failed passes|Missing/incomplete passes|Requests min/median/max|Failed requests min/median/max|" +
  "Successful req/s min/median/max|Candidate|Result|Missing required work|First 200 from container start ms|Successful request ms|p50 ms|p99 ms|CPU %|" +
  "CPU us/request|Steady MiB|Failed %|Adapter|Source|Identity bytes|Browser-offer declared coding|Browser-offer bytes").split("|"));
const numeric = /^(?:-?\d+(?:,\d{3})*(?:\.\d+)?)(?:(?:\s*[,/-]\s*)-?\d+(?:,\d{3})*(?:\.\d+)?)*(?: \[-?\d+(?:,\d{3})*(?:\.\d+)?(?:, |–|-)-?\d+(?:,\d{3})*(?:\.\d+)?\])?(?: \(\d+\/\d+\)| \(unverified partial\))?$/;
const scopeName = /^(?:Overview|Timed [Oo]utcomes|Corten efficiency|Feature Qualification|Rotating pages \(en-US\/fr-FR\/de-DE\)|en-US|fr-FR|de-DE|Locale-neutral JSON|(?:Memory|HTTP) source(?: · (?:Identity|Browser) offer)?|Cold start|Fixed \d+ req\/s|(?:64|256)-user closed loop|Untimed entity samples)$/;
const adapterMark = /^(?<app>[a-z][a-z0-9-]*)(?: \* \(\d+ of \d+ passes\))?(?: \(stopped: \d+ of \d+ passes\))?(?: \[.*\])?$/;
const isNativeCell = (value) => publicWords.has(value) || numeric.test(value);
const nativeVerdicts = {
  complete: "The native report marks this run complete.",
  failed: "The native report records failures. This is not a complete baseline.",
  incomplete: "The native report does not establish a complete baseline.",
  scoped: "The native report is not a complete baseline: shared checks passed, but some adapters are excluded.",
  unreported: "Read the per-adapter gates and load outcomes below; this is not an overall pass verdict.",
};

function nativeTables(markdown) {
  const tables = [];
  let scope = [], current = null, status = "unreported", verdict;
  for (const raw of markdown.split(/\r?\n/)) {
    const line = raw.trim();
    if (line.startsWith("|") && line.endsWith("|")) {
      const cells = line.slice(1, -1).split("|").map((c) => c.trim());
      if (!current) {
        if (!cells.every((c) => nativeColumns.has(c))) continue;
        current = { scope: scope.filter(Boolean).join(" / "), columns: cells, rows: [] };
        tables.push(current);
      } else if (!cells.every((c) => /^:?-{3,}:?$/.test(c))) {
        requireThat(cells.length === current.columns.length, "native report table width differs");
        current.rows.push(cells.map((cell, i) => {
          if (isNativeCell(cell)) return cell;
          const mark = adapterMark.exec(cell);
          if (current.columns[i] === "Framework" && mark && adapterIds.has(mark.groups.app)) {
            return cell.includes(" * ") || cell.includes("(stopped:") ? "Fail: " + mark.groups.app : mark.groups.app;
          }
          return "not published";
        }));
      }
      continue;
    }
    current = null;
    const heading = /^(#{2,4}) (.+)$/.exec(line);
    if (heading) {
      const level = heading[1].length - 2;
      scope = scope.slice(0, level);
      if (scopeName.test(heading[2])) scope[level] = heading[2];
    }
    const scoped = /^\*\*NOT A BASELINE: (.+); comparison eligible: (.+)\*\*$/.exec(line);
    if (scoped) {
      status = "scoped";
      const excluded = scoped[1].split(", ").map((item) => /^([a-z][a-z0-9-]*) excluded \((failed|incomplete)\)$/.exec(item));
      requireThat(excluded.every(Boolean), "unrecognized native exclusion");
      verdict = { excluded: excluded.map(([, app, outcome]) => ({ app, outcome })),
        eligible: scoped[2] === "none" ? [] : scoped[2].split(", ") };
    } else if (/^\*\*COMPLETE\*\*/.test(line)) status = "complete";
    else if (/^\*\*(?:COMPLETE ATTEMPT|FAILED)/.test(line)) status = "failed";
    else if (/^\*\*(?:INCOMPLETE|PRELIMINARY|COMPLETE MIXED)/.test(line)) status = "incomplete";
  }
  requireThat(tables.length, "native report has no recognized comparison tables");
  return { status, ...(verdict ? { verdict } : {}), tables };
}

function showNative({ status, verdict, reader, tables }, group) {
  requireThat(Object.hasOwn(nativeVerdicts, status) && Array.isArray(tables) && tables.length, "invalid saved native tables");
  requireThat(reader === undefined || /^[a-f0-9]{40}$/.test(reader), "invalid saved reporter commit");
  requireThat((status === "scoped") === (verdict !== undefined) && (verdict === undefined
    || Array.isArray(verdict.excluded) && verdict.excluded.every(({ app, outcome }) => adapterIds.has(app) && ["failed", "incomplete"].includes(outcome))
    && Array.isArray(verdict.eligible) && verdict.eligible.every((app) => adapterIds.has(app))), "invalid saved native verdict");
  const validCell = (value) => typeof value === "string" && (isNativeCell(value)
    || (value.startsWith("Fail: ") && adapterIds.has(value.slice(6))));
  for (const { scope, columns, rows } of tables) {
    requireThat(typeof scope === "string" && (!scope || scope.split(" / ").every((title) => scopeName.test(title)))
      && Array.isArray(columns) && columns.length && columns.every((c) => nativeColumns.has(c))
      && Array.isArray(rows) && rows.every((row) => Array.isArray(row) && row.length === columns.length && row.every(validCell)),
    "invalid saved native table");
  }
  const adapterId = (label) => label.replace(/^Fail: /, "");
  const catalogHeadlines = tables.filter(({ columns }) => columns[0] === "Framework"
    && columns.some((c) => c === "Memory page successful req/s" || c === "Memory page req/s"));
  const positiveRate = (rate) => numeric.test(rate) && !rate.endsWith(" (unverified partial)")
    && Number(rate.split(" ")[0].replaceAll(",", "")) > 0;
  const hasComparisonRows = (complete = false) => {
    const hasMetric = (table, metric) => {
      const i = table.columns.indexOf(metric);
      return i >= 0 && table.rows.some((row) => {
        if (!adapterIds.has(adapterId(row[0])) || !numeric.test(row[i])) return false;
        if (!complete) return true;
        if (row[0] !== adapterId(row[0])) return false;
        return group === "json-api"
          ? /^[1-9]\d*$/.test(row[i]) && positiveRate(row[table.columns.indexOf("req/s")] ?? "")
          : positiveRate(row[i]);
      });
    };
    return group === "catalog-page"
      ? catalogHeadlines.some((table) => table.columns.some((metric) => metric.startsWith("Memory page ") && hasMetric(table, metric)))
      : group === "json-api"
        ? tables.some((table) => table.columns[0] === "App" && hasMetric(table, "Verified passes"))
        : tables.some((table) => table.columns[0] === "Framework" && hasMetric(table, "req/s"));
  };
  const hasAdmission = group === "localized-marketplace" && tables.some(({ columns, rows }) =>
    columns[0] === "Candidate" && columns[1] === "Result"
    && rows.some(([app, result]) => adapterIds.has(app) && ["admitted", "excluded, not timed"].includes(result)));
  requireThat(hasComparisonRows() || hasAdmission, "native report has no comparison or admission rows");
  requireThat(status !== "complete" || hasComparisonRows(true), "complete native report has no verified comparison rows");
  if (group === "catalog-page") {
    const outcomes = tables.find((t) => t.columns[3] === "Passed / failed / requested passes");
    if (outcomes) for (const headline of catalogHeadlines) {
      headline.columns = [...headline.columns, "Timed result"];
      headline.rows = headline.rows.map((row) => {
        const adapter = adapterId(row[0]);
        const runs = outcomes.rows.filter(([app]) => app === adapter).map((r) => r[3].split("/").map(Number));
        const verdict = adapter !== row[0] || runs.some(([, failed]) => failed > 0) ? "Fail" :
          runs.length === 6 && runs.every(([pass, fail, asked]) => pass === asked && fail === 0 && asked > 0) ? "Pass" : "Incomplete";
        return [...row, verdict];
      });
    }
  }
  const methods = {
    "catalog-page": "Headline rates are median successful requests per second at 64 users [min, max], with measured/requested passes. The timed-outcome table keeps losses at other loads visible.",
    "localized-marketplace": "Rates are native medians [min–max]. Requests/s counts all requests, including failed requests; read it alongside Failed %. Stopped and failed profiles keep their observed outcomes. Admission describes feature parity, not timed success.",
    "json-api": "Headline req/s, p95 and resource figures are medians of the 64-user (sat64) passes [min, max]; they are not proof of saturation. Headline req/s counts attempted requests, including failures. See Timed Outcomes for successful requests per second at each load. Missing or unverified results are not zeroes or baseline comparisons.",
  };
  const scopedLine = verdict && "Excluded: " + verdict.excluded.map(({ app, outcome }) => app + " (" + outcome + ")").join(", ")
    + ". Comparison eligible: " + (verdict.eligible.join(", ") || "none") + ".";
  const readerLine = reader && "Read with the native reporter at " + code(reader) + ".";
  return [nativeVerdicts[status], scopedLine, readerLine, methods[group], ...tables.map(({ scope, columns, rows }) =>
    (scope ? "### " + scope + "\n\n" : "") + table(columns, rows))].filter(Boolean).join("\n\n");
}

async function reportSource(group, path, meta, remote, reporterRoot) {
  if (!remote) {
    const saved = read(path, "summary.json");
    requireThat(saved.schema === "benchmark-publication/v1" && isDeepStrictEqual(saved.run, meta),
      "compact summary does not belong to the recorded run");
    return saved.data;
  }
  if (group === "live-delivery" || group === "recoverable-live") {
    meta.architecture = reconcile(meta.architecture, liveArchitecture(join(dirname(path), "pass-1"), remote));
    return live(dirname(path), meta);
  }
  const saved = read(dirname(path), basename(path));
  const measured = saved.code?.commit ?? saved.commit ?? saved.provenance?.commit;
  requireThat(measured === meta.commit, "summary and runner commits differ");
  if (group === "localized-marketplace" || group === "client-heavy") {
    const model = publicModel(group === "localized-marketplace" ? saved.host?.cpu : saved.provenance?.cpu);
    meta.cpuModel = reconcile(meta.cpuModel, model);
  }
  if (summarize[group]) return summarize[group](saved);
  const script = realpathSync(join(reporterRoot, "bench", native[group], "report.mjs"));
  const reader = execFileSync("git", ["-C", reporterRoot, "rev-parse", "HEAD"], { encoding: "utf8" }).trim();
  requireThat(/^[a-f0-9]{40}$/.test(reader), "reporter checkout has no commit");
  // The native reporters also import scripts/ and read the root package.json, so the whole checkout must match HEAD.
  const dirty = execFileSync("git", ["-C", reporterRoot, "status", "--porcelain", "--untracked-files=no"], { encoding: "utf8" }).trim();
  requireThat(!dirty, "reporter checkout has local changes; use a clean checkout so the cited commit is the code that ran");
  // assume-unchanged and skip-worktree hide edits from git status, so refuse either flag.
  const flagged = execFileSync("git", ["-C", reporterRoot, "ls-files", "-v"], { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 }).split("\n").filter((line) => line && !line.startsWith("H "));
  requireThat(!flagged.length, "reporter checkout hides files from git status; clear assume-unchanged and skip-worktree");
  // A regular file, not a symlink that could point outside the cited tree.
  const entry = execFileSync("git", ["-C", reporterRoot, "ls-files", "-s", "--", `bench/${native[group]}/report.mjs`], { encoding: "utf8" });
  requireThat(/^100(644|755) /.test(entry), "reporter entry point is not a regular file tracked at the cited commit");
  requireThat(script === join(realpathSync(reporterRoot), "bench", native[group], "report.mjs"), "reporter entry point resolves outside the reporter checkout");
  if (group === "localized-marketplace") {
    requireThat(!saved.split && !saved.options.part, "expected one Marketplace host");
    const { report } = await import(pathToFileURL(script).href);
    for (const [app, row] of Object.entries(saved.apps)) row.label = publicWords.has(app) ? app : "not published";
    return { ...nativeTables(report(saved)), reader };
  }
  // Read the actual run through its native reporter, not a neighboring saved report.md.
  let markdown;
  try {
    markdown = execFileSync(process.execPath, [script, path, ...(group === "catalog-page" ? ["--commit", meta.commit] : [])],
      { encoding: "utf8", cwd: reporterRoot, maxBuffer: 1024 * 1024, stdio: ["ignore", "pipe", "ignore"] });
  } catch {
    throw new Error("native reporter refused the run; use a compatible reporter checkout");
  }
  return { ...nativeTables(markdown), reader };
}

async function publish(group, input, reporterRoot) {
  const dir = resolve(input), output = join(here, group);
  const fromRemote = existsSync(join(dir, "remote.json"));
  requireThat(fromRemote || dir === output, "use the downloaded run directory (containing remote.json) or the published group directory");
  const run = read(dir, fromRemote ? "remote.json" : "run.json");
  const { group: recordedGroup, commit, size, region, startedAt, exitCode, summary, note, metadataSource } = run;
  requireThat(recordedGroup === group && /^[a-f0-9]{40}$/.test(commit) && id(size) && id(region)
    && /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(\.\d+)?Z$/.test(startedAt)
    && Number.isInteger(exitCode), "invalid or incomplete run metadata");
  requireThat(fromRemote || metadataSource === undefined || metadataSource === "manual", "invalid saved run metadata source");
  const manualMetadata = fromRemote ? note === "launcher died; collected manually" : metadataSource === "manual";
  const meta = { group, commit, size, region, startedAt, exitCode, ...(manualMetadata ? { metadataSource: "manual" } : {}) };
  // Preserve absent keys on older compact runs for the exact run/summary comparison.
  if (fromRemote || Object.hasOwn(run, "cpuModel")) meta.cpuModel = publicModel(run.cpuModel);
  if (fromRemote || Object.hasOwn(run, "architecture")) meta.architecture = architecture(run.architecture);
  const results = join(dir, "results");
  const path = fromRemote ? resolve(dir, summary ?? ("results/" + (group === "client-heavy" ? "result.json"
    : group === "live-delivery" || group === "recoverable-live" ? "coverage.json" : "summary.json"))) : dir;
  requireThat(!fromRemote || path.startsWith(results + sep), "summary must be inside the downloaded results");
  const source = await reportSource(group, path, meta, fromRemote ? run : null, reporterRoot);
  const data = JSON.stringify({ schema: "benchmark-publication/v1", run: meta, data: source }, null, 2) + "\n";
  const body = native[group] ? showNative(source, group) : render[group](source, group, meta);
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
  const [group, input, reporterRoot, ...extra] = process.argv.slice(2);
  requireThat(Object.hasOwn(groups, group) && !extra.length, "usage: node bench/results/publish.mjs <group> [remote-run-directory] [reporter-checkout]");
  await publish(group, input ?? join(here, group), reporterRoot ? resolve(reporterRoot) : repo);
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
