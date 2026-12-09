import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmdirSync, rmSync, symlinkSync, unlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath, pathToFileURL } from "node:url";
import { parse } from "yaml";
import { fixtureGitEnv } from "../../scripts/fixture-git.mjs";

const nativeAot = "bench/fullstack/apps/aspnet-aot";
const signedApt = `${nativeAot}/apt-update.sh`;
const root = new URL("../../", import.meta.url);

test("browser CI keeps its pinned Playwright base and prepares immutable-source Git", () => {
  const root = new URL("../../", import.meta.url);
  const workflow = parse(readFileSync(new URL(".github/workflows/ci.yml", root), "utf8"));
  const { steps } = workflow.jobs.smoke;
  const step = steps.find((entry) => entry.name === "Playwright's image");
  assert.ok(step);
  assert.match(step.run, /require\("@playwright\/test\/package\.json"\)\.version/);
  const base = steps.find((entry) => entry.id === "apparatus-base");
  const assembly = steps.find((entry) => entry.name === "Assemble the browser benchmark apparatus tools");
  assert.ok(steps.indexOf(base) < steps.indexOf(assembly) && steps.indexOf(assembly) < steps.indexOf(step));
  assert.match(base.run, /require\("@playwright\/test\/package\.json"\)\.version/);
  assert.match(base.run, /docker pull --platform linux\/amd64 "\$tag"\nbase=\$\(.*docker image inspect/);
  assert.match(assembly.run, /recipe=bench\/workloads\/test-tools.Dockerfile\nflags=.*PLAYWRIGHT_IMAGE=\$PLAYWRIGHT_BASE.*corten-playwright-tools/);
  assert.match(assembly.run, /else\n[^\n]+\n  docker build "\$\{flags\[@\]\}" \./);
  assert.equal(assembly.env.PLAYWRIGHT_BASE, "${{ steps.apparatus-base.outputs.base }}");
  const select = 'image="corten-playwright-tools"';
  assert.ok(step.run.includes('docker pull "$image"'));
  assert.ok(step.run.indexOf(select) < step.run.indexOf("PLAYWRIGHT=$run $image"));
  assert.ok(step.run.includes('PLAYWRIGHT_SOURCE=$run --user $(id -u):$(id -g) -e HOME=/tmp $image'));
  const sourceChecks = workflow.jobs.smoke.steps.find((entry) => entry.run?.includes("MIXED_BROWSER_TESTS=1 npm run check:groups:browser"));
  const [command, ...rest] = sourceChecks.run.trimEnd().split("\n");
  assert.equal(command, "$PLAYWRIGHT_SOURCE env MIXED_BROWSER_TESTS=1 npm run check:groups:browser");
  assert.deepEqual(rest, ['echo group-apparatus >> "$RUNNER_TEMP/ran"']);
  // The group whose step replays sources is the one that builds the test-tools image.
  assert.equal(sourceChecks.if, "contains(env.PARTS, ' group-apparatus ') && steps.apparatus-scope.outputs.decision != 'skip'");
  assert.ok(step.run.includes('if [[ "$PARTS" == *" group-apparatus "* ]]; then'));
  assert.doesNotMatch(step.run, /safe\.directory/);
  const dockerfile = readFileSync(new URL("test-tools.Dockerfile", import.meta.url), "utf8");
  assert.match(dockerfile, /^ARG PLAYWRIGHT_IMAGE\r?\nARG GIT_TOOLING=git-built\r?\nFROM \$\{PLAYWRIGHT_IMAGE\} AS playwright\r?\nFROM playwright AS build/m);
  assert.doesNotMatch(dockerfile, /launchpad|add-apt-repository/);
  assert.match(dockerfile, /RUN sh \/tmp\/verify-git\.sh\r?\nRUN --network=none tar -xf git\.tar/);
  assert.match(dockerfile, /FROM build AS git-built\r?\n[\s\S]*FROM \$\{GIT_TOOLING\} AS git-install\r?\n\r?\nFROM playwright\r?\nCOPY --from=git-install \/out\/ \/\r?\nRUN --network=none/);
  assert.match(dockerfile, /if git --no-replace-objects --no-lazy-fetch [^\n]+then exit 1/);
});

test("the tools image refuses a security source it did not move to the mirror", { skip: process.platform !== "linux" }, t => {
  const cwd = mkdtempSync(join(tmpdir(), "ci-apt-mirror-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  const dockerfile = readFileSync(new URL("test-tools.Dockerfile", import.meta.url), "utf8");
  const command = dockerfile.replace(/\\\r?\n/g, "").match(/^RUN (.*apt-get.*update.*)$/m)?.[1];
  assert.ok(command?.includes("sh /tmp/update-apt.sh"));
  copyFileSync(new URL(signedApt, root), join(cwd, "update-apt.sh"));
  const fixtureCommand = command.replace("/etc/apt/sources.list.d/ubuntu.sources", '"$SOURCES"')
    .replace("sh /tmp/update-apt.sh", "sh ./update-apt.sh");
  const sources = join(cwd, "ubuntu.sources"), calls = join(cwd, "calls");
  writeFileSync(join(cwd, "apt-get"), `#!/bin/sh
if test "$*" = '--print-uris update'; then
  sed -n "s|^URIs: \\(.*\\)/$|'\\1/dists/noble-security/InRelease' target 0 |p" "$SOURCES"
else
  printf '%s\\n' "$*" >> "$CALLS"
fi
`, { mode: 0o700 });
  const key = "Signed-By: /usr/share/keyrings/ubuntu-archive-keyring.gpg\n";
  for (const [scheme, status] of [["https", 1], ["http", 0]]) {
    writeFileSync(sources, `URIs: ${scheme}://security.ubuntu.com/ubuntu/\nSuites: noble-security\n${key}`);
    const r = spawnSync("/bin/sh", ["-ec", fixtureCommand],
      { cwd, env: { PATH: `${cwd}:/usr/bin:/bin`, SOURCES: sources, CALLS: calls }, encoding: "utf8", timeout: 5000 });
    assert.ifError(r.error); assert.equal(r.status, status, r.stderr);
    assert.equal(existsSync(calls), status === 0);
    assert.equal(readFileSync(sources, "utf8"), `URIs: https://${status ? "security.ubuntu.com" : "azure.archive.ubuntu.com"}/ubuntu/\nSuites: noble-security\n${key}`);
  }
  assert.match(readFileSync(calls, "utf8"), /update -qq --error-on=any\n.*install -y -qq/);
});

test("both APT recipes use the same helper from their own build contexts", () => {
  const read = (file) => readFileSync(new URL(file, root), "utf8").replaceAll("\r\n", "\n");
  const recipe = "bench/workloads/test-tools.Dockerfile";
  assert.ok(read(`${nativeAot}/Dockerfile`).includes("COPY apt-update.sh /tmp/update-apt.sh\n"));
  assert.ok(read(recipe).includes(`COPY ${signedApt} /tmp/update-apt.sh\n`));
  assert.deepEqual(read(`${recipe}.dockerignore`).trimEnd().split("\n"), [
    "**", `!${signedApt}`, "!scripts/benchmark-evidence-git.sh", "!git-install.tar.gz",
  ]);
  const job = parse(read(".github/workflows/benchmark-evidence.yml")).jobs["evidence-tools"];
  assert.ok(job.steps.some(step => step.run === `python3 scripts/benchmark-evidence-apt.test.py --helper ${signedApt}`));
});

test("Native AOT only installs after verifying all four signed sources and updating", { skip: process.platform !== "linux" }, t => {
  const cwd = mkdtempSync(join(tmpdir(), "ci-aot-apt-mirror-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  const dockerfile = readFileSync(new URL(`${nativeAot}/Dockerfile`, root), "utf8");
  const command = dockerfile.replace(/\\\r?\n/g, "").match(/^RUN (sed -Ei .*apt-get.*update.*)$/m)?.[1];
  assert.ok(command?.includes("sh /tmp/update-apt.sh"));
  const fixtureCommand = command.replace("/etc/apt/sources.list.d/ubuntu.sources", '"$SOURCES"')
    .replace("sh /tmp/update-apt.sh", "sh ./update-apt.sh")
    .replace("rm -rf /var/lib/apt/lists/*", "true");
  assert.doesNotMatch(fixtureCommand, /\/var\/lib\/apt|\/etc\/apt/);
  copyFileSync(new URL(signedApt, root), join(cwd, "update-apt.sh"));
  const sources = join(cwd, "ubuntu.sources"), calls = join(cwd, "calls");
  writeFileSync(join(cwd, "apt-get"), `#!/bin/sh
if test "$*" = '--print-uris update'; then
  root=$(sed -n 's/^URIs: //p' "$SOURCES" | head -1)
  for suite in $SUITES; do
    printf "'%sdists/%s/InRelease' target 0\\n" "$root" "$suite"
  done
else
  printf '%s\\n' "$*" >> "$CALLS"
  case " $* " in
    *" update "*) printf '%s' "$UPDATE_LOG" >&2; exit "$UPDATE_EXIT";;
  esac
fi
`, { mode: 0o700 });
  const suites = "resolute resolute-updates resolute-backports resolute-security";
  const keyring = "Signed-By: /usr/share/keyrings/ubuntu-archive-keyring.gpg\n";
  // Real APT can suppress the size diagnostic once signature verification fails.
  // Exercise the retry classifier when both diagnostics reach the same transcript.
  const mixedFailure = [
    "E: Failed to fetch https://fixture.invalid/Packages.gz  File has unexpected size (102 != 101). Mirror sync in progress?",
    "W: OpenPGP signature verification failed: https://other.invalid fixture InRelease: NO_PUBKEY",
    "E: Some index files failed to download. They have been ignored, or old ones used instead.",
  ].join("\n") + "\n";
  for (const [scheme, exposed, update, status, log = ""] of [
    ["https", suites, 0, 1],
    ["http", "resolute resolute-updates resolute-security", 0, 1],
    ["http", `${suites} resolute-security`, 0, 1],
    ["http", suites, 124, 124],
    ["http", suites, 100, 100, mixedFailure],
    ["http", suites, 0, 0],
  ]) {
    writeFileSync(sources, `URIs: ${scheme}://archive.ubuntu.com/ubuntu/\nSuites: ${suites}\n${keyring}`);
    writeFileSync(calls, "");
    const r = spawnSync("/bin/sh", ["-ec", fixtureCommand], {
      cwd, env: { PATH: `${cwd}:/usr/bin:/bin`, SOURCES: sources, CALLS: calls, SUITES: exposed,
        UPDATE_EXIT: String(update), UPDATE_LOG: log },
      encoding: "utf8", timeout: 5000,
    });
    assert.ifError(r.error);
    assert.equal(r.status, status, r.stderr);
    assert.equal(readFileSync(calls, "utf8"), status === 1 ? "" :
      "-o Acquire::Retries=5 update -qq --error-on=any\n" +
      (status === 0 ? "install -y --no-install-recommends clang zlib1g-dev\n" : ""));
    assert.ok(readFileSync(sources, "utf8").endsWith(keyring));
  }
});

test("a substituted CI Git archive fails before extraction or another download", { skip: process.platform !== "linux" }, t => {
  const cwd = mkdtempSync(join(tmpdir(), "ci-git-release-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  writeFileSync(join(cwd, "curl"), '#!/bin/sh\nset -eu\nwhile test "$1" != -o; do shift; done\necho "$2" >> calls\nprintf substitute > "$2"\n', { mode: 0o700 });
  symlinkSync("/usr/bin/sha256sum", join(cwd, "sha256sum"));
  const script = fileURLToPath(new URL("../../scripts/benchmark-evidence-git.sh", import.meta.url));
  const r = spawnSync("/bin/sh", [script], { cwd, env: { PATH: cwd, HOME: cwd }, encoding: "utf8", timeout: 5000 });
  assert.ifError(r.error); assert.equal(r.status, 1, r.stderr);
  assert.match(r.stdout, /git.tar.xz: FAILED/);
  assert.equal(readFileSync(join(cwd, "calls"), "utf8"), "git.tar.xz\n");
  assert.equal(existsSync(join(cwd, "git.tar")), false);
});

test("CI requires gpgv success and the pinned Git signing subkey and primary", { skip: process.platform !== "linux" }, t => {
  const root = mkdtempSync(join(tmpdir(), "ci-git-signer-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  // The preceding test exercises the actual archive hash. Here drive the verifier's
  // status interface without a live keyserver or the release signer's private key.
  const signing = "E1F036B1FEE7221FC778ECEFB0B5E88696AFE6CB", primary = "96E07AF25771955980DAD10020D04E5A713660A7";
  for (const [command, body] of Object.entries({
    curl: 'while test "$1" != -o; do shift; done; touch "$2"', sha256sum: "cat >/dev/null", gpg: "exit 0", xz: "exit 0",
    gpgv: 'test "$1 $2 $3 $4 $5 $6" = "--status-fd 1 --keyring $PWD/release-key.gpg git.tar.sign git.tar" || exit 8\necho "[GNUPG:] VALIDSIG $SIGNING ... $PRIMARY"\nexit "$CODE"',
  })) writeFileSync(join(root, command), `#!/bin/sh\n${body}\n`, { mode: 0o700 });
  for (const command of ["awk", "cat", "mkdir", "touch"]) symlinkSync("/usr/bin/" + command, join(root, command));
  for (const [label, key, signer, code, expected] of [
    ["approved", signing, primary, 0, 0], ["bad signature", signing, primary, 1, 1],
    ["foreign primary", signing, "OTHER", 0, 1], ["foreign subkey", "OTHER", primary, 0, 1],
  ]) {
    const cwd = join(root, label); mkdirSync(cwd);
    const script = fileURLToPath(new URL("../../scripts/benchmark-evidence-git.sh", import.meta.url));
    const r = spawnSync("/bin/sh", [script], { cwd, env: { PATH: root, HOME: cwd,
      SIGNING: key, PRIMARY: signer, CODE: String(code) }, timeout: 5000, encoding: "utf8" });
    assert.ifError(r.error); assert.equal(r.status, expected, label + ": " + r.stderr);
  }
});

test("Benchmark Evidence uses a verified main Git install only on direct PRs, or keeps the signed paths", () => {
  const workflow = parse(readFileSync(new URL("../../.github/workflows/benchmark-evidence.yml", import.meta.url), "utf8"));
  const shared = workflow.jobs["evidence-tools"], { steps } = workflow.jobs.evidence;
  const upload = shared.steps.find(step => step.id === "upload");
  const main = shared.steps.find(step => step.id === "main-tools");
  const exporter = shared.steps.find(step => step.id === "export");
  assert.deepEqual(shared.permissions, { contents: "read", actions: "read" });
  assert.deepEqual(workflow.jobs.evidence.permissions, shared.permissions);
  assert.equal(shared.if, "needs.scope.outputs.run == 'true' && !(github.event_name == 'workflow_dispatch' && (inputs.native_only || inputs.cold_tools))");
  assert.equal(main.if, "github.event_name == 'pull_request' && startsWith(github.workflow_ref, format('{0}/.github/workflows/benchmark-evidence.yml@', github.repository))");
  assert.match(main.run, /ci-apparatus-tools\.mjs/);
  assert.equal(exporter.if, "steps.main-tools.outputs.artifact == ''");
  assert.equal(exporter.env?.RESOLVED_PLAYWRIGHT_BASE, "${{ steps.main-tools.outputs.base }}");
  assert.match(exporter.run, / export "\$RUNNER_TEMP\/evidence-git" "\$RESOLVED_PLAYWRIGHT_BASE"/);
  assert.equal(upload.if, "steps.export.outcome == 'success'");
  assert.equal(upload.with.path, '${{ runner.temp }}/evidence-git/git-install.tar.gz');
  assert.equal(shared.outputs.artifact, '${{ steps.upload.outputs.artifact-id }}');
  assert.equal(shared.outputs["main-run"], '${{ steps.main-tools.outputs.run }}');
  assert.equal(shared.outputs["main-artifact"], '${{ steps.main-tools.outputs.artifact }}');
  assert.equal(shared.outputs["main-sha256"], '${{ steps.main-tools.outputs.sha256 }}');
  const download = steps.find(step => step.id === "download");
  assert.equal(download["continue-on-error"], true);
  assert.equal(download.with["artifact-ids"], '${{ needs.evidence-tools.outputs.artifact }}');
  assert.equal(download.with["run-id"], undefined);
  assert.equal(download.with["github-token"], undefined);
  const downloadMain = steps.find(step => step.id === "download-main");
  assert.equal(downloadMain["continue-on-error"], true);
  assert.equal(downloadMain.with["artifact-ids"], '${{ needs.evidence-tools.outputs.main-artifact }}');
  assert.equal(downloadMain.with["run-id"], '${{ needs.evidence-tools.outputs.main-run }}');
  assert.equal(downloadMain.with["github-token"], '${{ github.token }}');
  assert.equal(downloadMain.with["skip-decompress"], true);
  assert.equal(downloadMain.with["digest-mismatch"], "warn");
  const build = steps.findIndex((entry) => entry.run?.includes("benchmark-evidence-tools.sh reuse"));
  const install = steps.findIndex((entry) => entry.run === "npm ci");
  // Tool replay also reads the bench package's locked classic TypeScript archive.
  const bench = steps.findIndex((entry) => entry.run === "npm --prefix bench ci");
  assert.ok(install >= 0 && bench > install && bench < build);
  assert.equal(steps[build].env.MAIN_TOOL_SHA256, '${{ needs.evidence-tools.outputs.main-sha256 }}');
  assert.match(steps[build].run, /reuse-main .* "\$MAIN_TOOL_KEY" "\$MAIN_TOOL_SHA256"\n/);
  assert.match(steps[build].run, /if \[\[ "\$MAIN_DOWNLOAD_OUTCOME" == success \]\]; then\n[^\n]+ reuse-main [^\n]+\nelif \[\[ "\$DOWNLOAD_OUTCOME" == success \]\]; then\n[^\n]+ reuse [^\n]+\nelse\n[^\n]+\n[^\n]+ cold\nfi/);
  assert.ok(steps.slice(build + 1).some(step => step.run?.includes('npm run "check:groups:evidence:$SUITE"')));
});

test("Evidence image preparation never uses an unavailable main download or retries a rejected install cold",
  { skip: process.platform !== "linux" }, () => {
    const workflow = parse(readFileSync(new URL("../../.github/workflows/benchmark-evidence.yml", import.meta.url), "utf8"));
    const { run } = workflow.jobs.evidence.steps.find(step => step.name === "Verify the install and prepare the Git-capable Playwright image");
    const mock = 'bash() { printf "prepare:%s\n" "$2"; return "${PREPARE_STATUS:-0}"; }\n';
    for (const [main, same, result, wanted] of [
      ["success", "skipped", 0, "reuse-main"],
      ["failure", "skipped", 0, "cold"],
      ["skipped", "success", 0, "reuse"],
      ["skipped", "failure", 0, "cold"],
      ["success", "skipped", 1, "reuse-main"],
    ]) {
      const r = spawnSync("bash", ["--noprofile", "--norc", "-e", "-c", mock + run], {
        env: { ...process.env, MAIN_DOWNLOAD_OUTCOME: main, DOWNLOAD_OUTCOME: same, PREPARE_STATUS: String(result) },
        encoding: "utf8", timeout: 5000,
      });
      assert.ifError(r.error);
      assert.equal(r.status, result, r.stderr);
      assert.deepEqual(r.stdout.trim().split("\n").filter(line => line.startsWith("prepare:")), [`prepare:${wanted}`]);
    }
  });

test("Benchmark Evidence binds the exact build inputs before letting Docker read the Git archive", { skip: process.platform !== "linux" }, t => {
  const root = new URL("../../", import.meta.url), cwd = mkdtempSync(join(tmpdir(), "ci-evidence-git-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  const script = "scripts/benchmark-evidence-tools.sh";
  const inputs = ["bench/workloads/test-tools.Dockerfile", "bench/workloads/test-tools.Dockerfile.dockerignore",
    signedApt, "scripts/benchmark-evidence-git.sh", script, "package-lock.json"];
  for (const path of inputs) {
    const dest = join(cwd, path);
    mkdirSync(dirname(dest), { recursive: true });
    copyFileSync(new URL(path, root), dest);
  }
  // The cross-run name binds the workflow too; the existing run receipt does not.
  const workflowPath = ".github/workflows/benchmark-evidence.yml";
  mkdirSync(dirname(join(cwd, workflowPath)), { recursive: true });
  copyFileSync(new URL(workflowPath, root), join(cwd, workflowPath));
  const artifact = join(cwd, "artifact"), archive = join(artifact, "git-install.tar.gz");
  const calls = join(cwd, "calls"), output = join(cwd, "output");
  const base = "mcr.microsoft.com/playwright@sha256:" + "a".repeat(64);
  const env = { ...process.env, PATH: `${cwd}:${process.env.PATH}`, CALLS: calls, OUTPUT_ARCHIVE: archive,
    GITHUB_SHA: "b".repeat(40), GITHUB_RUN_ID: "100", GITHUB_OUTPUT: output, BASE: base, PULL_STATUS: "0" };
  writeFileSync(join(cwd, "docker"), `#!/bin/sh
set -eu
printf '%s\\n' "$*" >> "$CALLS"
case "$1" in
  image) printf '%s\\n' "$BASE" ;;
  buildx) printf 'stand-in archive' > "$OUTPUT_ARCHIVE" ;;
  pull) exit "$PULL_STATUS" ;;
esac
`, { mode: 0o700 });
  mkdirSync(artifact);
  const call = (args, overrides) => {
    const r = spawnSync("bash", [script, ...args], { cwd, env: { ...env, ...overrides }, encoding: "utf8", timeout: 8000 });
    assert.ifError(r.error);
    return r;
  };
  const exported = call(["export", artifact]);
  assert.equal(exported.status, 0, exported.stderr);
  const row = Object.fromEntries(readFileSync(output, "utf8").trimEnd().split("\n").map(line => line.split("=")));
  assert.equal(row.base, base);
  assert.match(row.input_key, /^[0-9a-f]{64}$/);
  assert.match(readFileSync(calls, "utf8"), /buildx build --platform linux\/amd64 [^\n]+ --target git-export /);
  const reuse = ["reuse", artifact, base, row.binding, row.sha256];
  const valid = call(reuse);
  assert.equal(valid.status, 0, valid.stderr);
  assert.match(readFileSync(calls, "utf8"), /pull --platform linux\/amd64 mcr\.microsoft\.com\/playwright@sha256:[a-f0-9]{64}/);
  assert.match(readFileSync(calls, "utf8"), /--build-arg GIT_TOOLING=git-reused/);
  const cold = call(["cold"]);
  assert.equal(cold.status, 0, cold.stderr);
  assert.match(readFileSync(calls, "utf8"), /build --platform linux\/amd64 --build-arg PLAYWRIGHT_IMAGE=mcr\.microsoft\.com\/playwright:v[^ \n]+-noble -f/);
  const pin = call(["base"]);
  assert.equal(pin.status, 0, pin.stderr);
  assert.equal(pin.stdout.trim(), base);
  const beforeFailedPull = readFileSync(calls, "utf8");
  const failedPull = call(["export", artifact], { PULL_STATUS: "124" });
  assert.equal(failedPull.status, 124, failedPull.stderr);
  assert.equal(readFileSync(calls, "utf8").slice(beforeFailedPull.length).trim().split("\n").length, 1);
  const beforeReuseBase = readFileSync(calls, "utf8");
  const reusedBase = call(["export", artifact, base], { PULL_STATUS: "124" });
  assert.equal(reusedBase.status, 0, reusedBase.stderr);
  const reuseBaseCalls = readFileSync(calls, "utf8").slice(beforeReuseBase.length).trim().split("\n");
  assert.equal(reuseBaseCalls.length, 1);
  assert.ok(reuseBaseCalls[0].startsWith(`buildx build --platform linux/amd64 --build-arg PLAYWRIGHT_IMAGE=${base} `));
  const beforeBadBase = readFileSync(calls, "utf8");
  assert.equal(call(["export", artifact, "mcr.microsoft.com/playwright:latest"]).status, 1);
  assert.equal(readFileSync(calls, "utf8"), beforeBadBase);
  const download = join(cwd, "download"), zipped = join(download, "install.zip");
  mkdirSync(download);
  const git = (...args) => {
    const r = spawnSync("git", args, { cwd: artifact, env: fixtureGitEnv(), encoding: "utf8", timeout: 5000 });
    assert.ifError(r.error);
    assert.equal(r.status, 0, r.stderr);
    return r.stdout.trim();
  };
  git("init", "--template=");
  git("add", "--", "git-install.tar.gz");
  const zip = () => {
    git("archive", "--format=zip", "--output", zipped, git("write-tree"));
    return createHash("sha256").update(readFileSync(zipped)).digest("hex");
  };
  const main = ["reuse-main", download, base, row.input_key, zip()];
  const verified = call(main, { GITHUB_RUN_ID: "101", GITHUB_SHA: "c".repeat(40) });
  assert.equal(verified.status, 0, verified.stderr);
  assert.match(verified.stdout, /verified main-run Git install/);
  const previous = readFileSync(calls, "utf8");
  const refuse = (args, overrides) => {
    const r = call(args, overrides);
    assert.equal(r.status, 1, r.stderr);
    assert.match(r.stderr, /does not match this run and its build inputs/);
    assert.equal(readFileSync(calls, "utf8"), previous);
  };
  refuse(reuse, { GITHUB_RUN_ID: "101" });
  refuse(reuse, { GITHUB_SHA: "c".repeat(40) });
  refuse(["reuse", artifact, base.replace(/a$/, "b"), row.binding, row.sha256]);
  refuse(["reuse", artifact, "sha256:" + "a".repeat(64), row.binding, row.sha256]);
  const mismatch = /main Git install does not match the declared build inputs/;
  const badDigest = /main Git archive digest does not match the verified artifact/;
  const refuseMain = (args = main, reason = mismatch) => {
    const r = call(args);
    assert.equal(r.status, 1, r.stderr);
    assert.match(r.stderr, reason);
    assert.equal(readFileSync(calls, "utf8"), previous);
  };
  refuseMain(["reuse-main", download, base.replace(/a$/, "b"), row.input_key, main[4]]);
  refuseMain(["reuse-main", download, base, "unknown", main[4]]);
  refuseMain(["reuse-main", download, base, row.input_key, "f".repeat(64)], badDigest);
  for (const path of inputs.filter(path => path !== script)) {
    const original = readFileSync(join(cwd, path));
    writeFileSync(join(cwd, path), Buffer.concat([original, Buffer.from("\n")]));
    refuse(reuse);
    writeFileSync(join(cwd, path), original);
  }
  // The main-run name binds the workflow as well as the reusable install recipe.
  for (const path of [...inputs, workflowPath]) {
    const pathInFixture = join(cwd, path);
    const original = readFileSync(pathInFixture);
    writeFileSync(pathInFixture, Buffer.concat([original, Buffer.from("\n")]));
    refuseMain();
    writeFileSync(pathInFixture, original);
  }
  writeFileSync(archive, "changed archive");
  refuse(reuse);
  unlinkSync(archive);
  refuse(reuse);
  const validZip = readFileSync(zipped);
  writeFileSync(join(artifact, "extra"), "not an install");
  git("add", "--", "extra");
  refuseMain(["reuse-main", download, base, row.input_key, zip()],
    /main Git archive must contain only git-install\.tar\.gz/);
  writeFileSync(zipped, "not a zip");
  refuseMain(main, badDigest);
  unlinkSync(zipped);
  refuseMain(main, badDigest);
  const other = join(cwd, "other.zip");
  writeFileSync(other, validZip);
  symlinkSync(other, zipped);
  refuseMain(main, badDigest);
  unlinkSync(zipped);
  writeFileSync(zipped, validZip);
  writeFileSync(join(download, ".extra"), "");
  refuseMain(main, badDigest);
});

test("Django qualification checks its Playwright install and resource cleanup without Docker", () => {
  const suite = fileURLToPath(new URL("../fullstack/apps/django/qualify-production.test.mjs", import.meta.url));
  const run = spawnSync(process.execPath, ["--experimental-vm-modules", "--test", suite], { encoding: "utf8", timeout: 30000 });
  assert.ifError(run.error);
  assert.equal(run.status, 0, run.stdout + run.stderr);
});

test("the harness's classic compiler loads only from the bench install, and its absence names the install", async (t) => {
  const repo = fileURLToPath(new URL("../../", import.meta.url));
  // Every harness importer goes through bench/typescript.mjs: a bare import beside only the
  // root install would load 7.0.2, which has no classic API. Nested apps have their own
  // packages; the validation test's sources are evaluated by the worker's pinned loader,
  // and this test's own probe below shows the fallback.
  const nested = spawnSync("git", ["-C", repo, "ls-files", "bench/**/package.json"], { encoding: "utf8" }).stdout.split("\n")
    .filter((path) => path && path !== "bench/package.json").map((path) => dirname(path) + "/");
  const grep = spawnSync("git", ["-C", repo, "grep", "-l", "-E", "(from |import\\(|require\\()[\"']typescript[\"']", "--", "bench"], { encoding: "utf8" });
  assert.ok([0, 1].includes(grep.status));
  assert.deepEqual(grep.stdout.split("\n").filter((path) => path && !nested.some((dir) => path.startsWith(dir))),
    ["bench/workloads/cloud-validation.test.mjs", "bench/workloads/tooling.test.mjs"]);

  const temp = mkdtempSync(join(tmpdir(), "bench-classic-compiler-")), links = [];
  t.after(() => {
    // Remove only our links, nonrecursively, so neither real install can be touched.
    for (const link of links) { assert.ok(lstatSync(link).isSymbolicLink()); if (process.platform === "win32") rmdirSync(link); else unlinkSync(link); }
    rmSync(temp, { recursive: true, force: true });
  });
  const link = (target, path) => { mkdirSync(dirname(path), { recursive: true }); symlinkSync(target, path, "junction"); links.push(path); };
  const root7 = realpathSync(join(repo, "node_modules/typescript")), bench6 = realpathSync(join(repo, "bench/node_modules/typescript"));
  // Each case is its own checkout layout with the root's 7.0.2 installed and the real entry point.
  const layout = (name, benchCompiler) => {
    const checkout = join(temp, name);
    link(root7, join(checkout, "node_modules/typescript"));
    if (benchCompiler) link(benchCompiler, join(checkout, "bench/node_modules/typescript"));
    mkdirSync(join(checkout, "bench"), { recursive: true });
    copyFileSync(join(repo, "bench/typescript.mjs"), join(checkout, "bench/typescript.mjs"));
    return pathToFileURL(join(checkout, "bench/typescript.mjs")).href;
  };
  const absent = layout("absent");
  // The control is real: from bench/, a bare import resolves the root's compiler.
  const probe = spawnSync(process.execPath, ["--input-type=module", "-e", 'import ts from "typescript"; console.log(ts.version, typeof ts.createSourceFile);'],
    { cwd: join(temp, "absent/bench"), encoding: "utf8" });
  assert.equal(probe.stdout.trim(), "7.0.2 undefined");
  const install = /run npm --prefix bench ci/;
  await assert.rejects(import(absent), install);
  await assert.rejects(import(layout("root-compiler-at-bench-path", root7)), install);
  const ts = (await import(layout("installed", bench6))).default;
  assert.equal(ts.version, JSON.parse(readFileSync(join(repo, "bench/package-lock.json"), "utf8")).packages["node_modules/typescript"].version);
  assert.equal(ts.createSourceFile("probe.js", "let x = 1;", ts.ScriptTarget.Latest).statements.length, 1);
});
