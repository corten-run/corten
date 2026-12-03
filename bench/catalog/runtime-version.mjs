// Image observations, not an app's declared deployment or a timed sample.
// Only normalized version fields are saved, never paths, warnings, or Docker errors.
import assert from "node:assert/strict";

export const runtimeReceiptFile = "runtime-observations.json";
const receiptSchema = "catalog-runtime-observations/v1";
const triplet = /^(\d{1,4}\.\d{1,4}\.\d{1,4})$/;
const dotted = /^\d{1,4}(?:\.\d{1,4}){1,3}$/;
const javaBuild = /^\d{1,4}(?:\.\d{1,4}){0,4}\+\d{1,4}$/;
const major = /^\d{1,4}$/;
const simple = (engine, argv, prefix = "") => ({
  engine, argv,
  parse(text) {
    const match = text.startsWith(prefix) && triplet.exec(text.slice(prefix.length));
    return match ? { engine, version: match[1] } : null;
  },
});
const node = simple("node", ["node", "--version"], "v");
const python = simple("python", ["python", "--version"], "Python ");
const php = {
  engine: "php",
  argv: ["frankenphp", "version"],
  parse(text) {
    const match = /^FrankenPHP v(\d{1,4}\.\d{1,4}\.\d{1,4}) PHP (\d{1,4}\.\d{1,4}\.\d{1,4}) Caddy v\d{1,4}\.\d{1,4}\.\d{1,4}(?: h1:[A-Za-z0-9+/]{43}=)?$/.exec(text);
    return match ? { engine: "php", version: match[2], frankenphp: match[1] } : null;
  },
};
const jvm = {
  engine: "java",
  argv: ["java", "--version"],
  parse(text) {
    const lines = text.split(/\r?\n/);
    const release = /^openjdk (\d{1,4}(?:\.\d{1,4}){0,4}) \d{4}-\d{2}-\d{2}$/.exec(lines[0]);
    const runtime = /^OpenJDK Runtime Environment Temurin-([\d.]+\+\d{1,4}) \(build \1\)$/.exec(lines[1]);
    const vm = /^OpenJDK 64-Bit Server VM Temurin-([\d.]+\+\d{1,4}) \(build \1, [a-z ,]+\)$/.exec(lines[2]);
    const build = runtime?.[1];
    return lines.length === 3 && release && build === vm?.[1] && build?.split("+")[0] === release[1]
      ? { engine: "java", version: build, distributor: "temurin" } : null;
  },
};
const dotnet = {
  engine: "dotnet",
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
  engine: "elixir",
  argv: ["/app/bin/item_page", "eval", String.raw`
    build = case File.open("/app/releases/OTP_VERSION", [:read], &IO.binread(&1, 32)) do
      {:error, :enoent} -> []
      {:ok, bytes} when is_binary(bytes) and byte_size(bytes) < 32 ->
        version = String.trim(bytes)
        if not Regex.match?(~r/\A[0-9]{1,4}(?:\.[0-9]{1,4}){1,3}\z/, version), do: raise("invalid OTP build version")
        [version]
      _ -> raise "unreadable OTP build version"
    end
    IO.puts(Enum.join(["corten-runtime:", System.version(), System.otp_release(), to_string(:erlang.system_info(:version))] ++ build, " "))
  `],
  parse(text) {
    // The release can send emulator boot warnings to the same stream as eval.
    const rows = text.split(/\r?\n/).filter(line => line.startsWith("corten-runtime:"));
    const match = rows.length === 1 && /^corten-runtime: (\d{1,4}\.\d{1,4}\.\d{1,4}) (\d{1,4}) (\d{1,4}(?:\.\d{1,4}){1,3})(?: (\d{1,4}(?:\.\d{1,4}){1,3}))?$/.exec(rows[0]);
    if (!match) return null;
    const [, version, otpMajor, erts, otpBuild] = match;
    if (otpBuild && otpBuild.split(".")[0] !== otpMajor) return null;
    return { engine: "elixir", version, otpMajor, erts, ...(otpBuild ? { otpBuild } : {}) };
  },
};
const probes = new Map([
  ...["astro", "express", "nextjs", "nuxt", "react-router", "sveltekit", "tanstack-start"].map(app => [app, node]),
  ["aspnet", dotnet], ["django", python], ["fastapi", python], ["laravel", php], ["phoenix", elixir],
  ["rails", simple("ruby", ["ruby", "-e", "puts RUBY_VERSION"])], ["spring", jvm],
]);
const imageId = /^sha256:[a-f0-9]{64}$/;
const unavailable = (reason) => ({ status: "unavailable", reason });
const probeFailures = ["unbound-image", "probe-output-limit", "probe-deadline", "probe-failed", "unrecognized-version"];
const matches = (pattern, value) => typeof value === "string" && pattern.exec(value)?.[0] === value;
const exact = (row, keys) => row !== null && typeof row === "object" && !Array.isArray(row)
  && Object.keys(row).length === keys.length && keys.every((key) => Object.hasOwn(row, key));
function validObservation(row, app, image) {
  const engine = probes.get(app)?.engine;
  if (row?.status === "unavailable") {
    return exact(row, ["status", "reason"]) && (engine ? probeFailures.includes(row.reason) : row.reason === "no-runtime-probe");
  }
  const base = ["status", "imageId", "engine"];
  if (!engine || row?.status !== "observed" || row.imageId !== image || row.engine !== engine) return false;
  switch (engine) {
    case "dotnet":
      return exact(row, [...base, "netCoreInstalled", "aspNetCoreInstalled"])
        && matches(triplet, row.netCoreInstalled) && matches(triplet, row.aspNetCoreInstalled);
    case "java":
      return exact(row, [...base, "version", "distributor"]) && row.distributor === "temurin" && matches(javaBuild, row.version);
    case "php":
      return exact(row, [...base, "version", "frankenphp"]) && matches(triplet, row.version) && matches(triplet, row.frankenphp);
    case "elixir": {
      const build = Object.hasOwn(row, "otpBuild");
      return exact(row, [...base, "version", "otpMajor", "erts", ...(build ? ["otpBuild"] : [])])
        && matches(triplet, row.version) && matches(major, row.otpMajor) && matches(dotted, row.erts)
        && (!build || matches(dotted, row.otpBuild) && row.otpBuild.split(".")[0] === row.otpMajor);
    }
    default:
      return exact(row, [...base, "version"]) && matches(triplet, row.version);
  }
}

export function verifyRuntimeReceipt(receipt, summary) {
  assert.ok(exact(receipt, ["schema", "commit", "apps"]) && receipt.schema === receiptSchema
    && receipt.commit === summary.commit && exact(receipt.apps, summary.group.apps), "runtime observation inventory differs");
  for (const app of summary.group.apps) {
    const row = receipt.apps[app], image = summary.apps[app].imageId;
    assert.ok(exact(row, ["imageId", "observation"]) && matches(imageId, image) && row.imageId === image
      && validObservation(row.observation, app, image), "runtime observation fields or image binding differ");
  }
  return receipt.apps;
}

export async function collectRuntimeReceipt(summary, runImage) {
  const rows = [];
  for (const app of summary.group.apps) {
    const image = summary.apps[app].imageId;
    rows.push([app, { imageId: image, observation: await observeRuntime((probe) => runImage(app, probe), { app, image }) }]);
  }
  const receipt = { schema: receiptSchema, commit: summary.commit, apps: Object.fromEntries(rows) };
  verifyRuntimeReceipt(receipt, summary);
  return receipt;
}

export async function observeRuntime(runImage, { app, image }) {
  const probe = probes.get(app);
  if (!probe) return unavailable("no-runtime-probe");
  if (!matches(imageId, image)) return unavailable("unbound-image");
  let output;
  try {
    output = await runImage({ image, argv: probe.argv, timeout: 10_000, maxStdoutBytes: 4096 });
  } catch (error) {
    if (error?.code === "CATALOG_PROBE_UNBOUND") return unavailable("unbound-image");
    if (error?.code === "CATALOG_STDOUT_LIMIT") return unavailable("probe-output-limit");
    return unavailable(error?.exit?.expired === true ? "probe-deadline" : "probe-failed");
  }
  const observed = typeof output === "string" ? probe.parse(output) : null;
  const row = { status: "observed", imageId: image, ...observed };
  return validObservation(row, app, image) ? row : unavailable("unrecognized-version");
}
