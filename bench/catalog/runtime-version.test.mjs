import assert from "node:assert/strict";
import test from "node:test";
import { observeRuntime } from "./runtime-version.mjs";

const image = "sha256:" + "a".repeat(64);
const Id = "b".repeat(64);
const runId = "catalog-c1-test";
const runtime = { Id, Image: image, State: { Running: true }, Config: { Labels: { "run.corten.catalog": runId } } };
const context = { app: "nextjs", image, runtime, runId, startedId: Id };
const javaVersion = (release, date, patch) => [
  `openjdk ${release} ${date}`,
  `OpenJDK Runtime Environment Temurin-${release}+${patch} (build ${release}+${patch})`,
  `OpenJDK 64-Bit Server VM Temurin-${release}+${patch} (build ${release}+${patch}, mixed mode, sharing)`,
];

for (const [app, command, output, observed] of [
  ["nextjs", ["node", "--version"], "v26.13.1", { engine: "node", version: "26.13.1" }],
  ["django", ["python", "--version"], "Python 3.15.2", { engine: "python", version: "3.15.2" }],
  ["rails", ["ruby", "-e"], "4.0.10", { engine: "ruby", version: "4.0.10" }],
  ["laravel", ["frankenphp", "version"], "FrankenPHP v1.13.5 PHP 8.5.12 Caddy v2.11.9 h1:" + "a".repeat(43) + "=",
    { engine: "php", version: "8.5.12", frankenphp: "1.13.5" }],
  ["spring", ["java", "--version"], javaVersion("27.0.1.1", "2026-11-17", "4").join("\n"),
    { engine: "java", version: "27.0.1.1+4", distributor: "temurin" }],
  ["spring", ["java", "--version"], javaVersion("27.0.1.0.2", "2026-10-21", "1").join("\n"),
    { engine: "java", version: "27.0.1.0.2+1", distributor: "temurin" }],
  ["aspnet", ["dotnet", "--list-runtimes"], "Microsoft.AspNetCore.App 11.0.0 [/private/first]\r\nMicrosoft.NETCore.App 11.0.1 [/private/second]",
    { engine: "dotnet", netCoreInstalled: "11.0.1", aspNetCoreInstalled: "11.0.0" }],
  ["phoenix", ["/app/bin/item_page", "eval"], "warning canary\r\ncorten-runtime: 1.20.5 29 17.1.1", { engine: "elixir", version: "1.20.5", otpMajor: "29", erts: "17.1.1" }],
]) {
  test("observes normalized " + app + " version on the measured image", async () => {
    let calls = 0;
    const result = await observeRuntime(async (argv, opts) => {
      calls++;
      assert.deepEqual(argv.slice(0, 4), ["exec", Id, ...command]);
      assert.deepEqual(opts, { timeout: 10_000, maxStdoutBytes: 4096 });
      return output;
    }, { ...context, app });
    assert.equal(calls, 1);
    assert.deepEqual(result, { status: "observed", imageId: image, containerId: Id, ...observed });
  });
}

test("does not run a command on an unacknowledged, foreign, or dead app", async () => {
  for (const wrong of [
    { Image: "sha256:" + "c".repeat(64) }, { Id: "catalog-c1-reused-name" },
    { Id: "c".repeat(64) },
    { Config: { Labels: { "run.corten.catalog": "foreign" } } }, { State: { Running: false } },
  ]) {
    const result = await observeRuntime(() => assert.fail("wrong container ran"), { ...context, runtime: { ...runtime, ...wrong } });
    assert.deepEqual(result, { status: "unavailable", reason: "unbound-container" });
  }
  for (const startedId of [undefined, "a".repeat(12)]) {
    assert.deepEqual(await observeRuntime(() => assert.fail("unacknowledged start ran"), { ...context, startedId }),
      { status: "unavailable", reason: "unbound-container" });
  }
  const result = await observeRuntime(() => assert.fail("native app ran an unrelated runtime"), { ...context, app: "aspnet-aot" });
  assert.deepEqual(result, { status: "unavailable", reason: "no-runtime-probe" });
});

test("refuses malformed, ambiguous, or failed observations without saving their text", async () => {
  const installed = "Microsoft.AspNetCore.App 11.0.0 [/private]\nMicrosoft.NETCore.App 11.0.0 [/private]";
  for (const [app, value] of [["nextjs", "v26.13.1\nprivate canary"], ["laravel", "8.6.0 NTS"],
    ["aspnet", installed + "\nMicrosoft.NETCore.App 11.0.1 [/private]"], ["phoenix", "corten-runtime: 1.20.5 unknown 17.1.1"],
    ["phoenix", "corten-runtime: 1.20.5 29 17.1.1\ncorten-runtime: 1.20.6 29 17.1.1"]]) {
    assert.deepEqual(await observeRuntime(() => value, { ...context, app }), { status: "unavailable", reason: "unrecognized-version" });
  }
  for (const expired of [true, false]) {
    const error = Object.assign(new Error("private canary failure"), { exit: { expired } });
    assert.deepEqual(await observeRuntime(() => { throw error; }, context),
      { status: "unavailable", reason: expired ? "probe-deadline" : "probe-failed" });
  }
});

test("refuses contradictory or missing Temurin version lines", async () => {
  const [release, runtime, vm] = javaVersion("27.0.1.1", "2026-11-17", "4");
  for (const lines of [[release, runtime.replace("Temurin-27.0.1.1+4", "Temurin-26.0.2+5"), vm],
    [release, runtime, vm.replaceAll("27.0.1.1+4", "26.0.2+5")], [release, runtime]]) {
    assert.deepEqual(await observeRuntime(() => lines.join("\n"), { ...context, app: "spring" }),
      { status: "unavailable", reason: "unrecognized-version" });
  }
});
