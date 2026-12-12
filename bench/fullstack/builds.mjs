// How each app is built, for build.mjs: the image its toolchain is in, its build context, the
// commands of its Dockerfile's dependency layer and build step, and one edit to its item page's
// view. Kept apart from build.mjs so builds.test.mjs can check it without Docker. No side effects
// beyond apps.mjs's, which refuses a BENCH_TIER, BENCH_EDGE or BENCH_APPS it cannot read.
import { basename, resolve } from "node:path";
import { allApps, tier } from "./apps.mjs";
import { edgeBase } from "./edge.mjs";
import { quote } from "./round.mjs";

/**
 * @typedef {{
 *   tools: string,
 *   stage?: string,
 *   context: string,
 *   workdir: string,
 *   env?: Record<string, string>,
 *   dockerfile?: string,
 *   setup?: string,
 *   add?: string,
 *   deps: string,
 *   build?: string,
 *   dev?: string,
 *   check?: string,
 *   test?: string,
 *   edits?: { kind: string, edit: string, from: string, to: string }[],
 *   timings?: { bin: string, own: string[], touch: string },
 *   ra?: { at: string, expect: string, features?: string[] },
 *   edit: string,
 *   change?: { from: string, to: string },
 * }} Recipe
 */

/**
 * The edit every rebuild makes: a title on the price-alert form's submit button, in the file that
 * holds the item page's markup for it. Each app's file has exactly one such button
 * (builds.test.mjs checks it), and the change means the same thing in every framework. An app
 * whose markup is not HTML (Maud) says how in its recipe's `change`.
 */
export const button = { from: '<button type="submit">', to: '<button type="submit" title="Set the price alert">' };

/** The htmx their Dockerfiles ADD (checked by its digest), into the directory each serves it from. */
const htmx = (/** @type {string} */ dest) => `--checksum=sha256:a0abb04f2f45a1f89d1d4844023245537e5e6014c87b144553e0607b4cc32130 https://unpkg.com/htmx.org@4.0.1/dist/htmx.min.js ${dest}`;

/** cargo fetch's flag for the platform it runs on, so it downloads no other platform's crates. */
const hostTarget = '--target "$(rustc -vV | sed -n "s/^host: //p")"';

const node = (/** @type {string} */ file, /** @type {Record<string, string>=} */ env) => ({
  // Match the Browser-related Dockerfiles until their emitted assets are checked.
  tools: "node:26.13.1-trixie-slim@sha256:615a27817f7b9508f0de73eb1cc8fc8894ab122bee56c1a7a568b72cd1032067",
  context: "",
  workdir: "/app",
  env,
  deps: "npm ci --no-audit --no-fund",
  // The Dockerfiles prune dev dependencies after building; a rebuild needs them, and Docker's
  // rebuild starts from the install layer before the prune, so the prune is left out.
  build: "npm run build",
  edit: file,
});

/** How long docker-rebuild.mjs gives each measured image build before it stops it. */
export const rebuildTimeoutMs = 20 * 60_000;

/**
 * The apps' recipes. `context` is relative to the repository root (empty: the app's directory
 * under bench/fullstack/apps), as is `stage`'s Dockerfile; `edit` and `timings.touch` are relative
 * to the context. `stage` names a stage of the app's Dockerfile to build `tools` from; otherwise
 * `tools` is an image. `dev` is the build a development loop runs after each save (`corten dev`
 * runs `cargo build`), for the apps whose dev loop compiles; the others' dev servers compile what
 * a request needs as it comes, which this does not measure. `add` is what the Dockerfile ADDs from
 * the network after copying the source (an ADD line's arguments). `setup` runs once in the source
 * image, untimed, for what the steps need that the toolchain image lacks (bash and GNU date on
 * Alpine, an empty Go build cache). The Rust Dockerfiles fetch and compile their crates in one
 * step; `cargo fetch` (for the build's own platforms) is this benchmark's, so downloading is timed
 * apart from compiling as in the other apps. `dockerfile` is the app's Dockerfile, relative to the
 * repository root, when it is not in its context. `timings` asks for cargo's per-crate
 * timings and rustc's passes and macro expansion for one binary, whose own crates' names start
 * with one of `own`.
 *
 * An app whose server runs its source as written has no `build`: FastAPI's Python and Express's
 * EJS templates are compiled by the server as it first uses them, so its Dockerfile has nothing
 * after the dependency step, and a round records its build and rebuild as none rather than a time.
 *
 * For the Rust apps, the editor's and the tests' loops too: `check` is what an editor runs for its
 * diagnostics after a save (rust-analyzer's check on save is `cargo check --all-targets`, with the
 * features its documentation has an editor set; Corten's checks card-market alone, standing in for
 * an app of one crate), and `test` compiles the tests without running them. `edits`
 * are other kinds of change than the button's, each measured as a development rebuild: `kind`
 * names it, `edit` is its file (relative to the context) and `from` must appear in it once.
 * `ra` is where rust-analyzer.mjs asks the language server for completions: in `edit`'s file,
 * inside the item page's markup, at the `|` in `at` (which, without it, appears there once),
 * where the list must offer `expect`; `features` are the cargo features an editor sets.
 * @type {Record<string, Recipe>}
 */
export const recipes = {
  corten: {
    tools: "rust:1-trixie",
    context: ".",
    dockerfile: "examples/card-market/Dockerfile",
    workdir: "/src",
    // zstd from the image's libzstd, as the Dockerfile builds it.
    env: { ZSTD_SYS_USE_PKG_CONFIG: "1" },
    // The workspace's lockfile names every example's dependencies, so this downloads more than
    // card-market builds; the build compiles only what card-market needs.
    deps: `cargo fetch --locked ${hostTarget}`,
    build: "cargo build --release --locked -p card-market",
    dev: "cargo build -p card-market",
    check: "cargo check -p card-market --all-targets",
    test: "cargo test -p card-market --no-run",
    edit: "examples/card-market/src/views/alert.rs",
    edits: [
      { kind: "handler", edit: "examples/card-market/src/app.rs", from: "for v in found.iter().take(4) {", to: "for v in found.iter().take(5) {" },
      {
        kind: "shared type",
        edit: "examples/card-market/src/model.rs",
        from: "#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToJson)]\npub struct Summary {",
        to: "#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToJson)]\npub struct Summary {",
      },
      { kind: "message", edit: "examples/card-market/locales/en.json", from: '"near_mint": "Near Mint",', to: '"near_mint": "Near mint",' },
      {
        kind: "route",
        edit: "examples/card-market/src/main.rs",
        from: "    pub struct Sitemap;\n",
        to: '    pub struct Sitemap;\n\n    #[route("/humans.txt", get = app::robots)]\n    pub struct Humans;\n',
      },
    ],
    timings: { bin: "card-market", own: ["corten", "card-market"], touch: "examples/card-market/src/main.rs" },
    ra: { at: "{form.|errors.form_message()}", expect: "errors" },
  },
  leptos: {
    tools: "bb-tools-leptos",
    stage: "bench/fullstack/apps/leptos",
    context: "",
    workdir: "/src",
    env: { CARGO_HOME: "/var/cache/cargo" },
    deps: `cargo fetch ${hostTarget} --target wasm32-unknown-unknown`,
    build: "cargo leptos build --release --cargo-locked",
    dev: "cargo leptos build",
    // The server's code, as Leptos's documentation has rust-analyzer check it.
    check: "cargo check --features ssr --all-targets",
    test: "cargo test --features ssr --no-run",
    edit: "src/app.rs",
    ra: { at: "value=item.|title.clone()/>", expect: "title", features: ["ssr"] },
  },
  topcoat: {
    tools: "bb-tools-topcoat",
    stage: "bench/fullstack/apps/topcoat",
    context: "",
    workdir: "/src",
    env: { CARGO_HOME: "/var/cache/cargo" },
    deps: `cargo fetch --locked ${hostTarget}`,
    build: "cargo build --release --locked && topcoat asset bundle --release",
    dev: "cargo build --locked",
    check: "cargo check --locked --all-targets",
    test: "cargo test --locked --no-run",
    edit: "src/main.rs",
    ra: { at: 'name="title" value=(&item.|title)>', expect: "title" },
  },
  "axum-maud": {
    tools: "rust:1.100.1-trixie@sha256:df62ac7989cb1de3fe91497ed50fdb5148534baafcb75bdabef0a5f7b965f7a2",
    context: "",
    workdir: "/src",
    env: { CARGO_HOME: "/var/cache/cargo" },
    deps: `cargo fetch --locked ${hostTarget}`,
    build: "cargo build --release --locked",
    dev: "cargo build --locked",
    check: "cargo check --locked --all-targets",
    test: "cargo test --locked --no-run",
    edit: "src/pages.rs",
    ra: { at: 'value=(item.|title);', expect: "title" },
    change: { from: 'button type="submit" {', to: 'button type="submit" title="Set the price alert" {' },
  },
  gin: {
    tools: "bb-tools-gin",
    stage: "bench/fullstack/apps/gin",
    context: "",
    workdir: "/src",
    // templ's install leaves its packages built in the cache, which the app's build would reuse.
    setup: "apk add --no-cache bash coreutils sed && go clean -cache -modcache",
    deps: "go mod download",
    build: 'templ generate && CGO_ENABLED=0 go build -trimpath -ldflags="-s -w" -o /out/itempage .',
    dev: "templ generate && go build -o /tmp/itempage .",
    edit: "views.templ",
  },
  drogon: {
    tools: "bb-tools-drogon",
    stage: "bench/fullstack/apps/drogon",
    context: "",
    workdir: "/src",
    add: htmx("static/htmx.min.js"),
    // Drogon at the commit its Dockerfile pins, built and installed as the Dockerfile does: a C++
    // app's framework, compiled from source as the Rust apps' are.
    deps: [
      "git init --quiet /drogon",
      "git -C /drogon fetch --quiet --depth 1 https://github.com/drogonframework/drogon 571161281fb14bc583a33d84b527985cb7b084cf",
      "git -C /drogon checkout --quiet FETCH_HEAD",
      "git -C /drogon submodule update --quiet --init --depth 1",
      'test "$(git -C /drogon rev-parse HEAD)" = 571161281fb14bc583a33d84b527985cb7b084cf',
      'test "$(git -C /drogon/trantor rev-parse HEAD)" = 350875b76576466a50383d379178c90001179a76',
      "cmake -S /drogon -B /drogon/build -DCMAKE_BUILD_TYPE=Release -DBUILD_EXAMPLES=OFF -DBUILD_ORM=OFF -DBUILD_TESTING=OFF",
      'cmake --build /drogon/build -j"$(nproc)"',
      "cmake --install /drogon/build",
      "rm -rf /drogon",
    ].join(" && "),
    build: 'cmake -S . -B build -DCMAKE_BUILD_TYPE=Release && cmake --build build -j"$(nproc)"',
    dev: 'cmake -S . -B debug -DCMAKE_BUILD_TYPE=Debug && cmake --build debug -j"$(nproc)"',
    edit: "views/ItemPage.csp",
  },
  // A matched round (BENCH_TIER=matched) builds Next.js as the tier's image is built: with the
  // profile (apps.mjs, buildArgs; the Dockerfile's PROFILE and EDGE_HOST arguments).
  nextjs: node("app/items/[id]/interactive.tsx", { NEXT_TELEMETRY_DISABLED: "1", ...(tier === "matched" && { PROFILE: "matched", EDGE_HOST: new URL(edgeBase(allApps.nextjs, "outside")).host }) }),
  "tanstack-start": node("src/routes/items.$id.tsx"),
  sveltekit: node("src/routes/items/[id]/+page.svelte"),
  "react-router": node("app/routes/item.tsx"),
  astro: node("src/pages/items/[id].astro"),
  nuxt: node("app/pages/items/[id].vue"),
  aspnet: {
    tools: "mcr.microsoft.com/dotnet/sdk:11.0.101@sha256:6a14ece77c00a311b43289dd63ba7ae5aec70242374648fb9c32e629a1434f7d",
    context: "",
    workdir: "/src",
    add: htmx("wwwroot/htmx.min.js"),
    deps: "dotnet restore",
    build: "dotnet publish -c Release -o /out --no-restore",
    edit: "Pages/Item.cshtml",
  },
  spring: {
    tools: "maven:3.10-eclipse-temurin-27@sha256:6cf6dbf7adbc1b36134edad7a1f0f0b3c1b2426f0ad9d1816e8aced6cee814c8",
    context: "",
    workdir: "/src",
    add: htmx("src/main/resources/static/htmx.min.js"),
    deps: "mvn -q -B dependency:go-offline",
    build: "mvn -q -B package -DskipTests",
    edit: "src/main/resources/templates/item.html",
  },
  django: {
    tools: "python:3.15.2-slim@sha256:08a4c22c92b79ec821a7ad49768480039ee5b7accac3955228e75366e30abc8e",
    context: "",
    workdir: "/app",
    env: { PYTHONDONTWRITEBYTECODE: "1", PYTHONUNBUFFERED: "1", DJANGO_SETTINGS_MODULE: "itempage.settings" },
    add: htmx("static/htmx.min.js"),
    deps: "pip install --no-cache-dir -r requirements.txt",
    build: "python -m django collectstatic --noinput -v 0",
    edit: "templates/item.html",
  },
  express: {
    tools: "node:26.15.0-trixie-slim@sha256:d1bc497dd8ceb2b022365a924f667bca16d1cfe64079911ede70f426a8346818",
    context: "",
    workdir: "/app",
    env: { NODE_ENV: "production" },
    add: htmx("static/htmx.min.js"),
    deps: "npm ci --no-audit --no-fund",
    edit: "views/item.ejs",
  },
  fastapi: {
    tools: "python:3.15.2-slim@sha256:08a4c22c92b79ec821a7ad49768480039ee5b7accac3955228e75366e30abc8e",
    context: "",
    workdir: "/app",
    env: { PYTHONDONTWRITEBYTECODE: "1", PYTHONUNBUFFERED: "1" },
    add: htmx("static/htmx.min.js"),
    deps: "pip install --no-cache-dir -r requirements.txt",
    edit: "templates/item.html",
  },
  rails: {
    tools: "bb-tools-rails",
    stage: "bench/fullstack/apps/rails",
    context: "",
    workdir: "/rails",
    deps: 'bundle install && rm -rf ~/.bundle/ "${BUNDLE_PATH}"/ruby/*/cache "${BUNDLE_PATH}"/ruby/*/bundler/gems/*/.git && bundle exec bootsnap precompile -j 1 --gemfile',
    build: "chmod +x bin/* && bundle exec bootsnap precompile -j 1 app/ lib/ && SECRET_KEY_BASE_DUMMY=1 ./bin/rails assets:precompile",
    edit: "app/views/items/show.html.erb",
  },
  laravel: {
    tools: "bb-tools-laravel",
    stage: "bench/fullstack/apps/laravel",
    context: "",
    workdir: "/app",
    deps: [
      "composer install --no-dev --no-interaction --no-scripts --no-autoloader --prefer-dist -q",
      "printf '%s %s\\n' 4c27d2845fa8819b3473eedb7334af4bf38ad114e02adbe5aad8bfe83042d0cd vendor/livewire/livewire/dist/livewire.min.js | sha256sum -c -",
      "cp /opt/livewire-assets/livewire.min.js /opt/livewire-assets/livewire.min.js.map /opt/livewire-assets/manifest.json vendor/livewire/livewire/dist/",
    ].join(" && "),
    build: [
      "cp .env.example .env && composer dump-autoload --optimize --no-dev -q",
      "php artisan key:generate --force -q && php artisan package:discover -q",
      "php artisan octane:install --server=frankenphp -n -q",
      "php artisan route:cache -q && php artisan view:cache -q",
    ].join(" && "),
    edit: "resources/views/livewire/price-alert.blade.php",
  },
  phoenix: {
    tools: "bb-tools-phoenix",
    stage: "bench/fullstack/apps/phoenix",
    context: "",
    workdir: "/app",
    deps: "mix deps.get --only prod && mix deps.compile",
    // --overwrite: a rebuild replaces the release the clean build made rather than asking.
    build: "mix compile && mix esbuild.install --if-missing && mix assets.deploy && mix release --overwrite",
    edit: "lib/item_page_web/live/item_live.ex",
  },
};

/**
 * `command` after touching `path`, quoted as one shell word: a route's file name can hold `$` or
 * brackets (`items.$id.tsx`, `[id]`), which the shell would otherwise read.
 */
export const touchThen = (/** @type {string} */ path, /** @type {string} */ command) => `touch ${quote(path)} && ${command}`;

/** Whether an app's builds are cargo's, whose output names each crate it compiles. */
export const cargoBuilds = (/** @type {Recipe} */ r) => /\bcargo\b/.test(r.build ?? "");

/** The edit an app's rebuilds make. */
export const changeOf = (/** @type {string} */ name) => recipes[name].change ?? button;

/** The app's Dockerfile, relative to the repository root. */
export const dockerfileOf = (/** @type {string} */ name) => recipes[name].dockerfile ?? `${contextOf(name)}/Dockerfile`;

/** The app's build context, relative to the repository root. */
export const contextOf = (/** @type {string} */ name) => recipes[name].context || `bench/fullstack/apps/${name}`;

/**
 * The cpSync filter that copies the directory `from` without the entries named in `skip`. The
 * directory itself is always copied, whatever its name: on a droplet the repository is /bench, and
 * the repository root's context leaves out "bench", which skipped the whole copy (a droplet round on
 * 2026-11-11 failed reading the file to edit, ENOENT). Names are skipped at any depth, not only at
 * the root as .dockerignore does.
 * @param {string} from
 * @param {Set<string>} skip
 */
export const copyFilter = (from, skip) => (/** @type {string} */ src) => resolve(src) === resolve(from) || !skip.has(basename(src));

/** The Dockerfile build.mjs builds an app's source image from: its toolchain and its context. */
export const sourceDockerfile = (/** @type {string} */ name) => {
  const r = recipes[name];
  return [
    `FROM ${r.tools}`,
    ...(r.setup ? [`RUN ${r.setup}`] : []),
    ...Object.entries(r.env ?? {}).map(([k, v]) => `ENV ${k}=${JSON.stringify(v)}`),
    `WORKDIR ${r.workdir}`,
    "COPY . .",
    ...(r.add ? [`ADD ${r.add}`] : []),
    "",
  ].join("\n");
};

/**
 * The script one measured step runs in its container: `command` with its output kept in a file
 * (the last lines printed when it fails), then its wall time, the CPU time the container used while
 * it ran (the cgroup's counter before and after, so neither the container's start nor another
 * cgroup's work counts) and the
 * peak of its anonymous memory (what the processes hold, without the page cache the build's
 * files fill, which the cgroup's own peak counts), sampled five times a second by bash's builtins
 * alone, so the sampler adds no processes' CPU time. It writes its peak when it is stopped. A
 * command that fails also reports how many processes the kernel killed for passing the
 * container's memory cap (memory.events' oom_kill), so a build that ran out of memory says so.
 * @param {string} command
 */
export const stepScript = (command) => [
  'scratch=$(mktemp -d "${TMPDIR:-/tmp}/corten-build-step.XXXXXXXXXX") || exit 1',
  "sampler=",
  'stop() { if [[ -n $sampler ]]; then kill "$sampler" 2>/dev/null; wait "$sampler" 2>/dev/null || :; sampler=; fi; }',
  "trap 'stop; rm -f -- \"$scratch/step.log\" \"$scratch/anon-peak\"; rmdir -- \"$scratch\"' EXIT",
  "get() { local k v; [[ -r $1 ]] || { echo 0; return; }; while read -r k v; do if [[ $k == \"$2\" ]]; then echo \"$v\"; return; fi; done < \"$1\"; echo 0; }",
  "usec() { get /sys/fs/cgroup/cpu.stat usage_usec; }",
  "anon() { local k v; while read -r k v; do if [[ $k == anon ]]; then a=$v; return; fi; done < /sys/fs/cgroup/memory.stat; }",
  "sample() { local m=0 a=0 t; exec {t}<> <(:); trap 'echo \"$m\" > \"$scratch/anon-peak\"; exit 0' TERM; while :; do anon; (( a > m )) && m=$a; read -r -t 0.2 -u \"$t\" _; done; }",
  "sample & sampler=$!",
  "c=$(usec); s=$(date +%s%N)",
  `if ! (${command}) > "$scratch/step.log" 2>&1; then stop; tail -n 80 "$scratch/step.log"; echo "BENCH oomKills $(get /sys/fs/cgroup/memory.events oom_kill)"; echo 'BENCH failed'; exit 1; fi`,
  "e=$(date +%s%N)",
  "stop",
  'cat "$scratch/step.log"',
  "echo \"BENCH ms $(( (e - s) / 1000000 ))\"",
  "echo \"BENCH cpuUsec $(( $(usec) - c ))\"",
  "echo \"BENCH anonPeakBytes $(cat \"$scratch/anon-peak\" 2>/dev/null || echo 0)\"",
].join("\n");

/**
 * The measurements in a step's output: `BENCH <key> <number>` lines.
 * @param {string} output
 * @returns {{ ms: number, cpuS: number, peakMiB: number, compiled?: string[] } | null}
 */
export function readStep(output) {
  /** @type {Record<string, number>} */
  const got = {};
  for (const line of output.split("\n")) {
    const m = /^BENCH (\w+) (\d+)\s*$/.exec(line);
    if (m) got[m[1]] = Number(m[2]);
  }
  // No memory sample means the sampler never ran, so the step's numbers are not to be trusted.
  if (!(got.ms >= 0 && got.cpuUsec >= 0 && got.anonPeakBytes > 0)) return null;
  // What cargo compiled (or checked), so a rebuild that compiled more than the edited crate shows it.
  const compiled = [...output.matchAll(/^\s+(?:Compiling|Checking) (\S+) v/gm)].map((m) => m[1]);
  return { ms: got.ms, cpuS: +(got.cpuUsec / 1e6).toFixed(1), peakMiB: Math.round(got.anonPeakBytes / 2 ** 20), ...(compiled.length ? { compiled } : {}) };
}

/** How many processes a failed step's container lost to its memory cap (0 when none, or not said). */
export const oomKills = (/** @type {string} */ output) => Number(/^BENCH oomKills (\d+)\s*$/m.exec(output)?.[1] ?? 0);

const isBuildImageId = (/** @type {unknown} */ id) => typeof id === "string" && /^sha256:[a-f0-9]{64}$/.test(id);

/** The Docker image store's inspect or commit must return exactly one full local image ID. */
export function buildImageId(/** @type {string} */ stdout) {
  const id = stdout.trim();
  if (!isBuildImageId(id)) throw new Error("Docker did not return a full build image ID");
  return id;
}

/** Check the links declared by the marked format; unmarked historical rows have no image claim. */
export function verifySavedBuildImages(/** @type {any} */ rows) {
  const invalid = () => { throw new Error("The saved build image receipts are invalid"); };
  const step = (/** @type {any} */ receipt, /** @type {string | undefined} */ from, hasOutput) => {
    if (!receipt || !isBuildImageId(receipt.inputImageId) || (from !== undefined && receipt.inputImageId !== from) ||
        (hasOutput ? !isBuildImageId(receipt.outputImageId) : Object.hasOwn(receipt, "outputImageId"))) invalid();
    return receipt.outputImageId;
  };
  for (const [name, row] of /** @type {[string, any][]} */ (Object.entries(rows ?? {}))) {
    if (!Object.hasOwn(row?.inputs ?? {}, "stepImages")) continue;
    const runs = row.inputs.runs;
    if (row.inputs.stepImages !== "docker-image-id/v1" || !Object.hasOwn(recipes, name) ||
        typeof row.complete !== "boolean" || !Number.isSafeInteger(runs) || runs < 1) invalid();
    const recipe = recipes[name];
    const list = (/** @type {any} */ series, /** @type {string | undefined} */ from, full = false) => {
      if (from === undefined || !Array.isArray(series?.runs) || !series.runs.length ||
          series.runs.length > runs || (full && series.runs.length !== runs)) invalid();
      for (const receipt of series.runs) step(receipt, from, false);
    };
    const child = (/** @type {any} */ receipt, /** @type {string | undefined} */ from, hasOutput) => {
      if (from === undefined) invalid();
      return step(receipt, from, hasOutput);
    };
    const deps = row.deps === undefined ? undefined : step(row.deps, undefined, true);
    if (row.complete && deps === undefined) invalid();
    if (row.complete && recipe.build === undefined && (row.build !== null || row.rebuild !== null)) invalid();
    const built = row.build == null ? undefined : child(row.build, deps, true);
    if (row.rebuild != null || (row.complete && recipe.build !== undefined)) list(row.rebuild, built, row.complete);
    if (row.complete && recipe.dev && !row.dev?.rebuild) invalid();
    const dev = row.dev === undefined ? undefined : child(row.dev?.clean, deps, true);
    if (row.dev?.rebuild !== undefined) list(row.dev.rebuild, dev, row.complete);
    for (const entry of Object.values(row.edits ?? {})) list(entry, dev);
    for (const receipt of Object.values(row.scale ?? {})) child(receipt, deps, false);
    for (const [group, key] of [[row.check, "again"], [row.test, "rebuild"]]) {
      if (group !== undefined) {
        const out = child(group?.clean, deps, true);
        if (group[key] !== undefined) list(group[key], out);
      }
    }
    if (row.mold !== undefined) {
      const prepared = child(row.mold?.setup, deps, true);
      list(row.mold?.rebuild, child(row.mold?.clean, prepared, true));
    }
    if (row.rustcStep !== undefined) child(row.rustcStep, built, false);
  }
  return rows;
}

/**
 * The units of cargo's `--timings` report (target/cargo-timings/cargo-timing.html), which holds
 * them as a JSON array in its script, `const UNIT_DATA = [...];`.
 * @param {string} html
 * @returns {{ name: string, version: string, target: string, start: number, duration: number }[]}
 */
export function timingUnits(html) {
  const start = html.indexOf("const UNIT_DATA = ");
  const end = html.indexOf("\n];", start);
  if (start < 0 || end < 0) throw new Error("cargo's timing report has no UNIT_DATA: its format changed");
  return JSON.parse(html.slice(start + "const UNIT_DATA = ".length, end + 2));
}

/**
 * Where a clean build's compile time went, from its timing units: each unit's seconds summed
 * (units run side by side, so the sum is more than the wall time), split between the app's own
 * crates and its dependencies, and the slowest units, each with when it started and ended (seconds
 * into the build), so what held up the app's own crates shows.
 * @param {{ name: string, target: string, start: number, duration: number }[]} units
 * @param {string[]} own name prefixes of the app's own crates
 */
export function crateCost(units, own) {
  const isOwn = (/** @type {string} */ name) => own.some((p) => name === p || name.startsWith(`${p}-`) || name.startsWith(`${p}_`));
  const sum = (/** @type {typeof units} */ list) => +list.reduce((n, u) => n + u.duration, 0).toFixed(1);
  const entry = (/** @type {typeof units[number]} */ u) => ({ name: u.name, target: u.target.trim(), seconds: u.duration, start: u.start, end: +(u.start + u.duration).toFixed(2) });
  return {
    units: units.length,
    unitSeconds: sum(units),
    ownSeconds: sum(units.filter((u) => isOwn(u.name))),
    dependencySeconds: sum(units.filter((u) => !isOwn(u.name))),
    own: units.filter((u) => isOwn(u.name)).map(entry),
    slowest: [...units].sort((a, b) => b.duration - a.duration).slice(0, 12).map(entry),
  };
}

/**
 * rustc's `-Ztime-passes` lines (`time: 1.234; rss: 1MB -> 2MB (+1MB) name`) of 0.05 s or more,
 * in order, its `total` line apart (the crate's compile time, or null without one), and its
 * `-Zmacro-stats` rows (name, uses, lines, average, bytes, average), the most lines first. The
 * passes nest, so they do not add up to the total: `finish_ongoing_codegen` holds `LLVM_passes`
 * and `LLVM_thinlto`, `link` holds `link_crate`, and in r14 card-market's passes summed to
 * 74.5 s against a total of 37.8 s (and cargo's `--timings` 37.9 s for the crate). Rounds to r14
 * kept `total` inside `passes`, so their `build.json` has it there.
 * @param {string} output
 */
export function rustcPasses(output) {
  /** @type {number | null} */
  let total = null;
  const passes = [];
  const macros = [];
  const num = (/** @type {string} */ s) => Number(s.replace(/[,_]/g, ""));
  // A name too long for its column is on a line of its own, with its numbers on the next.
  let wrapped = "";
  for (const line of output.replace(/\r/g, "").split("\n")) {
    const t = /^time:\s+([\d.]+);\s+rss:\s+(\S+)\s+->\s+(\S+)\s+\(\s*\S+\)\s+(\S+)\s*$/.exec(line);
    if (t && t[4] === "total") total = Number(t[1]);
    else if (t && Number(t[1]) >= 0.05) passes.push({ pass: t[4], seconds: Number(t[1]), rssAfter: t[3] });
    const row = /^macro-stats\s+(\S.*?)?\s+([\d,_]+)\s+([\d,_]+)\s+([\d,_.]+)\s+([\d,_]+)\s+([\d,_.]+)\s*$/.exec(line);
    if (row) {
      const name = row[1] ?? wrapped;
      if (name) macros.push({ macro: name, uses: num(row[2]), lines: num(row[3]), bytes: num(row[5]) });
      wrapped = "";
      continue;
    }
    const lone = /^macro-stats\s+(\S+)\s*$/.exec(line);
    wrapped = lone && !/^[=-]+$/.test(lone[1]) ? lone[1] : "";
  }
  return { total, passes, macros: macros.sort((a, b) => b.lines - a.lines).slice(0, 20) };
}

/**
 * The edit a Docker rebuild makes on its `run`th run (from 1): the button's change, with the run's
 * number in its title, so each run changes the file from what the run before it built, and no run
 * finds its own result in the cache.
 * @param {string} name
 * @param {number} run
 */
export const runChange = (name, run) => {
  const { from, to } = changeOf(name);
  return { from, to: to.replace("Set the price alert", `Set the price alert (${run})`) };
};

/**
 * The steps a BuildKit build ran rather than found in its cache, from its `--progress plain`
 * output: each step's first line (`#7 [build 4/4] RUN cargo build ...`) names it, and a step the
 * cache answered has a `#7 CACHED` line.
 * @param {string} output
 */
export function ranSteps(output) {
  /** @type {Map<string, string>} */
  const named = new Map();
  const cached = new Set();
  for (const line of output.split(/\r?\n/)) {
    const step = /^#(\d+) (\[[^\]]+\] .*)$/.exec(line);
    if (step && !named.has(step[1])) named.set(step[1], step[2]);
    const hit = /^#(\d+) CACHED$/.exec(line);
    if (hit) cached.add(hit[1]);
  }
  return [...named].filter(([id]) => !cached.has(id)).map(([, what]) => what);
}

/** Whether a build ran a `RUN` step, given the steps it ran (`ranSteps`): one that ran only copies did not build. */
export const ranARun = (/** @type {string[]} */ ran) => ran.some((step) => /^\[[^\]]+\] RUN /.test(step));

/**
 * The crates cargo compiled in a BuildKit build, from its `--progress plain` output
 * (`#7 12.1    Compiling corten v0.1.0 (/src/crates/corten)`), by name.
 * @param {string} output
 */
export const compiledIn = (output) => [...output.matchAll(/^#\d+ [\d.]+\s+Compiling (\S+) v/gm)].map((m) => m[1]);

/** The median of some numbers. */
export const median = (/** @type {number[]} */ xs) => [...xs].sort((a, b) => a - b)[Math.floor(xs.length / 2)];

/**
 * One app's row of the table `build.mjs` prints after a run, from its `build.json` entry. An app
 * with no build step (no `build` in its recipe) has no build or rebuild to time.
 * @param {string} name @param {any} e
 */
export function buildRow(name, e) {
  const s = (/** @type {number} */ ms) => `${(ms / 1000).toFixed(1)} s`;
  // Entries written before `complete` was recorded have none, and finished.
  if (e.failed || e.complete === false) return `| ${name} | FAILED: ${(e.failed ?? "stopped before it finished").split("\n")[0]} |`;
  const dev = e.dev ? `dev ${s(e.dev.clean.ms)}, after the edit ${s(e.dev.rebuild.ms)}` : "";
  const built = e.build
    ? [`build ${s(e.build.ms)}, ${e.build.cpuS} CPU-s, ${e.build.peakMiB} MiB`, `rebuild ${s(e.rebuild.ms)}, ${e.rebuild.cpuS} CPU-s`]
    : ["no build step", "nothing to rebuild"];
  return `| ${name} | deps ${s(e.deps.ms)} | ${built[0]} | clean ${s(e.clean.ms)}, ${e.clean.cpuS} CPU-s | ${built[1]} | ${dev} |`;
}
