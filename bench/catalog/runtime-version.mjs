// A standalone parity diagnostic, not an app's declared deployment or a timed sample.
// Only normalized version fields are saved, never paths, warnings, or Docker errors.
const triplet = /^(\d{1,4}\.\d{1,4}\.\d{1,4})$/;
const simple = (engine, argv, prefix = "") => ({
  argv,
  parse(text) {
    const match = text.startsWith(prefix) && triplet.exec(text.slice(prefix.length));
    return match ? { engine, version: match[1] } : null;
  },
});
const node = simple("node", ["node", "--version"], "v");
const python = simple("python", ["python", "--version"], "Python ");
const php = {
  argv: ["php", "-r", 'echo PHP_VERSION, " ", PHP_ZTS ? "ZTS" : "NTS";'],
  parse(text) {
    const match = /^(\d{1,4}\.\d{1,4}\.\d{1,4}) (ZTS|NTS)$/.exec(text);
    return match ? { engine: "php", version: match[1], threadSafety: match[2] } : null;
  },
};
const jvm = {
  argv: ["java", "--version"],
  parse(text) {
    const lines = text.split(/\r?\n/);
    const release = /^openjdk (\d{1,4}(?:\.\d{1,4}){0,3}) \d{4}-\d{2}-\d{2}$/.exec(lines[0]);
    const build = lines[1]?.match(/^OpenJDK Runtime Environment Temurin-[\d.+]+ \(build ([\d.]+\+\d{1,4})\)$/)?.[1];
    return release && build?.split("+")[0] === release[1] ? { engine: "java", version: build, distributor: "temurin" } : null;
  },
};
const dotnet = {
  argv: ["dotnet", "--list-runtimes"],
  parse(text) {
    const versions = new Map();
    for (const line of text.split(/\r?\n/)) {
      const match = /^(Microsoft\.(?:AspNetCore|NETCore)\.App) (\d{1,4}\.\d{1,4}\.\d{1,4}) \[[^\r\n[\]]+\]$/.exec(line);
      if (!match || versions.has(match[1])) return null;
      versions.set(match[1], match[2]);
    }
    if (versions.size !== 2) return null;
    // Installed shared runtimes, not a host resolution trace.
    return { engine: "dotnet", netCoreInstalled: versions.get("Microsoft.NETCore.App"),
      aspNetCoreInstalled: versions.get("Microsoft.AspNetCore.App") };
  },
};
const elixir = {
  argv: ["/app/bin/item_page", "eval",
    'IO.puts(Enum.join(["corten-runtime:", System.version(), System.otp_release(), to_string(:erlang.system_info(:version))], " "))'],
  parse(text) {
    // The release can send emulator boot warnings to the same stream as eval.
    const rows = text.split(/\r?\n/).filter(line => line.startsWith("corten-runtime:"));
    const match = rows.length === 1 && /^corten-runtime: (\d{1,4}\.\d{1,4}\.\d{1,4}) (\d{1,4}) (\d{1,4}(?:\.\d{1,4}){1,3})$/.exec(rows[0]);
    return match ? { engine: "elixir", version: match[1], otpMajor: match[2], erts: match[3] } : null;
  },
};
const probes = new Map([
  ...["astro", "express", "nextjs", "nuxt", "react-router", "sveltekit", "tanstack-start"].map(app => [app, node]),
  ["aspnet", dotnet], ["django", python], ["fastapi", python], ["laravel", php], ["phoenix", elixir],
  ["rails", simple("ruby", ["ruby", "-e", "puts RUBY_VERSION"])], ["spring", jvm],
]);
const imageId = /^sha256:[a-f0-9]{64}$/;
const containerId = /^[a-f0-9]{64}$/;
const unavailable = (reason) => ({ status: "unavailable", reason });

// The checker already snapshots the app container. Don't resolve its reusable name again.
export async function observeRuntime(docker, { app, image, runtime, runId }) {
  const probe = probes.get(app);
  if (!probe) return unavailable("no-runtime-probe");
  if (typeof image !== "string" || !imageId.test(image)
    || typeof runtime?.Id !== "string" || !containerId.test(runtime.Id)
    || runtime.Image !== image || runtime.Config?.Labels?.["run.corten.catalog"] !== runId
    || typeof runId !== "string" || !runId || runtime.State?.Running !== true) {
    return unavailable("unbound-container");
  }
  let output;
  try {
    output = await docker(["exec", runtime.Id, ...probe.argv], { timeout: 10_000 });
  } catch (error) {
    return unavailable(error?.exit?.expired === true ? "probe-deadline" : "probe-failed");
  }
  const observed = typeof output === "string" && output.length <= 4096 ? probe.parse(output.trim()) : null;
  return observed ? { status: "observed", imageId: image, containerId: runtime.Id, ...observed } : unavailable("unrecognized-version");
}
