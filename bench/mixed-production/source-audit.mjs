import assert from "node:assert/strict";
import { readFileSync, realpathSync } from "node:fs";
import { join, relative, isAbsolute } from "node:path";
import { isDeepStrictEqual } from "node:util";
import { springWebflux } from "../workloads/registry.mjs";
import { sha256 } from "./capture.mjs";

export { springWebflux };

export const djangoAsgi = Object.freeze({
  recipe: "mixed-production-django-asgi",
  deployment: "django-granian-asgi",
  buildProfile: "matched-asgi",
  entrypoint: null,
  command: Object.freeze(["sh", "-c", "python -m django migrate --noinput && exec python start_mixed_asgi.py"]),
  settings: "itempage.mixed_asgi_settings",
});

const deployments = [
  ["django", djangoAsgi, "djangoDeployment", "defaults-asgi"],
  ["spring", springWebflux, "springDeployment", "defaults-webflux"],
].map(([app, deployment, option, buildProfile]) => ({
  app, option, matched: deployment, defaults: Object.freeze({ ...deployment, buildProfile }),
}));

export function selectDefaultDeployments(options) {
  if (options.profile !== "defaults" || !options.build || options.buildRef) return;
  for (const { app, option, defaults } of deployments) {
    if (!options.apps || options.apps.includes(app)) options[option] = defaults.deployment;
  }
}

export function validateDeploymentOption(options) {
  for (const { app, option, matched } of deployments) {
    if (!Object.hasOwn(options, option)) continue;
    assert.ok(options[option] === matched.deployment
      && (options.profile === "matched" || options.profile === "defaults" && !options.buildRef)
      && options.build === true && !options.images && (!options.apps || options.apps.includes(app)),
    `Native deployment requires a fresh build including ${app}`);
  }
}

export function nativeDeployment(options, app) {
  const choice = deployments.find((d) => d.app === app);
  if (choice && options[choice.option] === choice.matched.deployment)
    return options.profile === "defaults" ? choice.defaults : choice.matched;
  return null;
}

export function verifyDeploymentCommand(config, deployment) {
  assert.ok(isDeepStrictEqual(config?.Entrypoint ?? null, deployment.entrypoint), "unexpected native image entrypoint");
  assert.ok(isDeepStrictEqual(config?.Cmd ?? null, deployment.command), "unexpected native image command");
  if (deployment.settings) assert.ok(config?.Env?.includes(`DJANGO_SETTINGS_MODULE=${deployment.settings}`), "unexpected Django ASGI image settings");
}

export function verifyImageDeployment(image, expected) {
  assert.ok(image?.nativeDeployment === expected?.deployment && image?.buildProfile === expected?.buildProfile,
    "native image deployment differs from the selected build");
}

export function buildInputPaths(app) {
  // Corten's Dockerfile copies the whole repository, unlike the other contexts.
  return app === "corten" ? ["."] : [`bench/fullstack/apps/${app}`];
}

export function sourceSnapshot(root, paths) {
  const files = {}, base = realpathSync(root);
  assert.ok(paths.length > 0 && new Set(paths).size === paths.length, "complete unique native build inputs required");
  for (const path of [...paths].sort()) {
    assert.ok(!isAbsolute(path) && !/[\\:]/.test(path) && path.split("/").every((p) => p && p !== "." && p !== ".."), "invalid native source path");
    const target = realpathSync(join(base, path)), rel = relative(base, target);
    assert.ok(!isAbsolute(rel) && rel !== ".." && !rel.startsWith("../") && !rel.startsWith("..\\"), "native source escaped build root");
    files[path] = readFileSync(target);
  }
  return { files, sourceFiles: Object.entries(files).map(([path, body]) => ({ path, sha256: sha256(body) })) };
}
