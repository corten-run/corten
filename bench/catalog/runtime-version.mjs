// Image observations, not an app's declared deployment or a timed sample.
// Only normalized version fields are saved, never paths, warnings, or Docker errors.
import { runtimeEngine, runtimeImageId, runtimeReceiptSchema, validRuntimeObservation, verifyRuntimeReceipt } from "./apparatus.mjs";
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
  argv: ["frankenphp", "version"],
  parse(text) {
    const match = /^FrankenPHP v(\d{1,4}\.\d{1,4}\.\d{1,4}) PHP (\d{1,4}\.\d{1,4}\.\d{1,4}) Caddy v\d{1,4}\.\d{1,4}\.\d{1,4}(?: h1:[A-Za-z0-9+/]{43}=)?$/.exec(text);
    return match ? { engine: "php", version: match[2], frankenphp: match[1] } : null;
  },
};
const jvm = {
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
const probes = { node, dotnet, python, php, elixir, ruby: simple("ruby", ["ruby", "-e", "puts RUBY_VERSION"]), java: jvm };
const unavailable = (reason) => ({ status: "unavailable", reason });

export async function collectRuntimeReceipt(summary, runImage) {
  const rows = [];
  for (const app of summary.group.apps) {
    const image = summary.apps[app].imageId;
    rows.push([app, { imageId: image, observation: await observeRuntime((probe) => runImage(app, probe), { app, image }) }]);
  }
  const receipt = { schema: runtimeReceiptSchema, commit: summary.commit, apps: Object.fromEntries(rows) };
  verifyRuntimeReceipt(receipt, summary);
  return receipt;
}

export async function observeRuntime(runImage, { app, image }) {
  const probe = probes[runtimeEngine(app)];
  if (!probe) return unavailable("no-runtime-probe");
  if (!runtimeImageId(image)) return unavailable("unbound-image");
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
  return validRuntimeObservation(row, app, image) ? row : unavailable("unrecognized-version");
}
