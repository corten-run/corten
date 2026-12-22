import { isIPv6 } from "node:net";

// Change the version when the public selection or screen changes.
export const version = "placement-trend/5";

export const outside = /\/work\/|\.(?:body|headers|raw-headers|map(?:\.gz)?|perf\.tools\.log)$|\/(?:serve-[^/]+\.log|raw-[^/]+\.log|counts-[^/]+\.csv)$/;
export const target = /^run\/(?:previous-head\/)?[^/]+\/target-[^/]+\//;
export const compiled = /\/bin\/(?:head|base)(?:-p\d+)?$|\.o$/;
export const library = /\.rlib$/;
export const wrapper = /^(?:drive\.(?:out|sh|log)|fetch\.out|status|trend-README\.md)$/;
export const receipt = /^(?:run\/|(?:run|setup)\.(?:out|exit)$|(?:started|ended)\.utc$|(?:refs|host)\.txt$)/;
// The names the kit writes under run/. Anything else there, such as an operator's note, refuses.
// Included: what a trend run can write when it differs or stops (expect.txt, refused.txt,
// issue.md) and build.sh's second pad, which a side with .text aligned beyond 16 bytes takes
// with no plan setting (second-pads.txt, <side>-p<n>-map.txt, placements.sha256,
// <side>-p<n>.map.gz). issue.md holds public pull request titles and bodies, and still refuses
// on any rule below. Left out: link-orders.txt and link-seeds.txt, which only a -shuffled class
// writes; the trend plan has none, and a plan that adds one needs a screen change with it.
export const receiptName = new RegExp("^(?:" + [
  "(?:A|A-again|B)\\.(?:body|headers|raw-headers)", "start-\\d+\\.(?:body|raw-headers)",
  "(?:bodies|confirmed|diff|verdicts?|starts|expect(?:-\\w+)?|refused|second-pads|placement|order|schedule|headers|declared|built-for|host-id|host|inputs-check|kit-sha256|sha256|(?:lock|refuse)-(?:base|head)|(?:base|head)-p\\d+(?:-map)?|bodies-\\w+)\\.txt",
  "(?:handoff|check|plan|mask|resolved|args|(?:record|link)-(?:base|head)|report)\\.json", "counts-\\w+\\.csv",
  "(?:raw-\\w+|serve-[AB]|progress|run|verify|build-(?:base|head)|(?:base|head)-p\\d+|turn-w?\\d+-(?:base|head)\\.perf\\.tools)\\.log",
  "[\\w-]+-(?:answers|build|plan|run)\\.out", "build-(?:base|head)\\.env", "(?:base|head)\\.map(?:\\.gz)?", "(?:base|head)-p\\d+\\.map\\.gz",
  "(?:build-env|resolved)\\.sh", "request\\.lua", "(?:inputs|placements)\\.sha256", "counts\\.perf", "report\\.(?:err|md)", "run-id",
  "(?:row|issue)\\.md", "server-env\\.txt", "Cargo\\.(?:toml|lock)", "main\\.rs", "cc", "pad\\d*-\\d+\\.s",
].join("|") + ")$");
export const probe = /\/probe\/src\/main\.rs$/;

// Never edit answers, plans, report inputs or exported source to make them pass.
const editable = /^(?:setup\.out|run\.out|run\/(?!.*\/work\/).+\/(?:[^/]+\.(?:log|env|out|map(?:\.gz)?)|host\.txt|server-env\.txt|resolved\.sh|args\.json|link-(?:head|base)\.json|cc))$/;
const address = /(?<![\d.])(?:\d{1,3}\.){3}\d{1,3}(?![\d.])/g;
// Loopback names no host, and tests that serve on it are ordinary source. The check reads a
// word in its place, so what stands around it still meets the other rules.
const loopback = /(?<![\d.])127\.0\.0\.1(?![\d.])/g;
const local = "machine-local path";
const system = "system path";
const account = "host user name";
const replacements = [
  [local, /\/root\/\.cargo\b/g, "[package directory]"],
  [local, /\/root\/\.rustup\b/g, "[toolchain directory]"],
  [local, /\/root(?=$|[,\s:])/gm, "[path removed]"],
  [local, /\/checkout\/src\/llvm-project\/llvm\b/g, "[path removed]"],
  [system, /\/usr\/(?:s?bin)\b(?!\/)/g, "[system path removed]"],
  [system, /\/(?:usr\/(?:local|bin|lib|share)|sys\/devices\/system\/cpu\/cpu\d+\/topology|etc\/apt\/mirrors)\b/g, "[system]"],
  ["private host name", /(?<=\.data\.rel)\.local\b/g, "[host removed]"],
  ["IP address", address, "[address removed]"],
  [account, /(?<=runs as )root\b/g, "[account removed]"],
];

const refused = [
  ["address", /(?:\d{1,3}\.){3}\d{1,3}/],
  // Quoted public routes such as "/private" and "/home" appear in plans and source; a quoted root does not.
  ["local path", /\/(?:home|root|tmp|var|opt|srv|Users|sys|private|mnt|checkout)\/|\/root(?=["'`])|%2[Ff](?:home|root|tmp|Users)\b|\b[A-Za-z]:[\\/]/],
  ["account or host", /\bruns as \w+|[\w.-]@[\w.-]+\.[a-z]{2,}\b|\.(?:internal|local|lan)\b/i],
  ["mirror", /\bmirrors?[-.:=]|\.mirrors?\.|\b(?:deb\.debian\.org|security\.debian\.org)\b/i],
];
const receiptOnly = [
  ["network path", /\\\\[\w.-]+\\[\w.-]/],
  ["system path", /\/(?:usr|etc)\//],
  ["account or host", /(?<![a-z\d])(?:hostname|username|user|account|login|logname|host)["']?\s*[:=]\s*["']?(?!x86_64-unknown-linux-gnu\b)[\w.-]+|[\w.-]@[\w.-]/i],
  ["credential", /(?<![a-z\d])(?:[\w-]*(?:token|secret|password|passwd|api[_-]?key))["']?\s*[:=]\s*["']?[^\s"',}]|\bauthorization\s*:|\bbearer\s+\S/i],
  ["hardware address", /(?<![\w:-])[\da-f]{2}([:-])[\da-f]{2}(?:\1[\da-f]{2}){4}(?![\w:-])/i],
];

// Every colon-bounded piece of a hex and colon run, so a colon or a run before or after
// an address cannot hide it ("<v6>: refused", "::<v6>").
function hasIPv6(run) {
  const cuts = [0];
  for (let i = 0; i < run.length; i++) if (run[i] === ":") cuts.push(i, i + 1);
  cuts.push(run.length);
  // The longest address without an IPv4 tail has 39 characters; cuts are in order.
  for (let i = 0; i < cuts.length; i++) for (let j = i + 1; j < cuts.length && cuts[j] - cuts[i] <= 39; j++) {
    const piece = run.slice(cuts[i], cuts[j]);
    if (piece.length > 1 && piece !== "::" && isIPv6(piece)) return true;
  }
  return false;
}

export function check(text, source = false) {
  // A run starts after a non-word character, or after a label's colon ("peer:<v6>"); in
  // "std::fmt" the second colon follows a colon, so a Rust path does not start one. An address
  // after an underscore ("ip_<v6>") is still found from its own first colon.
  for (const { 0: run, index } of text.matchAll(/(?:(?<![\w:])|(?<=[a-z\d]:)(?=[\da-f]))[\da-f:]*:[\da-f:]*(?![\w:])/gi)) {
    // A Rust path after a generic, as in `<T>::add`, is not an address; a bare `::<hex>` names no host.
    if (text[index - 1] === ">" && /^::[a-f\d]{1,4}$/i.test(run)) continue;
    if (run.length > 1 && hasIPv6(run)) throw Error("unscreened IPv6 address");
  }
  if (source) text = text.replaceAll(loopback, "loopback");
  for (const [reason, pattern] of source ? refused : [...refused, ...receiptOnly]) {
    if (pattern.test(text)) throw Error("unscreened " + reason);
  }
}

export function screen(path, text, roots) {
  const reasons = new Set();
  function replace(reason, pattern, value) {
    text = text.replaceAll(pattern, () => {
      reasons.add(reason);
      return value;
    });
  }
  if (editable.test(path)) {
    for (const [root, value] of roots) replace(local, root, value);
    if (path === "setup.out") {
      replace("package mirror hostname", /(?<=https?:\/\/)[\w.-]+(?:\/apt\/droplet-agent)?/g, "[mirror removed]");
    }
    // The earlier exports also masked this pronoun in the copied wrapper.
    if (path.endsWith("/wrap/cc")) replace(account, /\bits\b/g, "[account removed]");
    for (const rule of replacements) replace(...rule);
  }
  // A literal invalid import in the token parser's source tests, not a host path.
  check(path.endsWith("/work/crates/corten-macros/src/dtcg.rs") ? text.replaceAll('"C:/t.json"', "") : text,
    path.includes("/work/"));
  // Whatever the patterns above know, the run's own directories never leave.
  for (const [root] of roots) {
    const encoded = encodeURIComponent(root);
    if (text.includes(root) || text.includes(encoded) || text.includes(encoded.replaceAll("%2F", "%2f")))
      throw Error("unscreened machine-local path");
  }
  return { text, reason: reasons.size ? "privacy: original replaced (" + [...reasons].sort().join("; ") + ")" : null };
}

// The same relative paths were withheld in both December 14 and 15 exports,
// including examples in documentation and tests. Never substitute in source.
// placement-trend/3 adds two tests that name a loopback address:
// crates/corten/src/tests/mcp_apps.rs and crates/corten/src/tests/time.rs.
export const excludedSource = new Set([
  "README.md",
  "crates/corten-cli/kit/meter.css",
  "crates/corten-cli/kit/was/meter.css.d86a4903e358211a",
  "crates/corten-cli/kit/was/meter.css.f44b402cdd1c3a5a",
  "crates/corten-cli/src/dev.rs",
  "crates/corten-cli/src/fmt.rs",
  "crates/corten-cli/src/fmt/stub.rs",
  "crates/corten-cli/src/json.rs",
  "crates/corten-cli/src/listed.rs",
  "crates/corten-cli/src/main.rs",
  "crates/corten-cli/src/new.rs",
  "crates/corten-cli/src/profile.rs",
  "crates/corten-cli/src/ui.rs",
  "crates/corten-cli/template/Dockerfile",
  "crates/corten-cli/template/README.md",
  "crates/corten-cli/tests/dev.rs",
  "crates/corten-cli/tests/profile.rs",
  "crates/corten-cluster/src/hub.rs",
  "crates/corten-cluster/src/lib.rs",
  "crates/corten-cluster/src/tests.rs",
  "crates/corten-feed/src/lib.rs",
  "crates/corten-macros/src/assets.rs",
  "crates/corten-macros/src/component.rs",
  "crates/corten-macros/src/css-scan-cases.json",
  "crates/corten-macros/src/deserialize.rs",
  "crates/corten-macros/src/html.rs",
  "crates/corten-macros/src/lib.rs",
  "crates/corten-macros/src/messages.rs",
  "crates/corten-macros/src/route.rs",
  "crates/corten-macros/src/routes.rs",
  "crates/corten-ui/src/number_field.rs",
  "crates/corten/js/corten.js",
  "crates/corten/js/dist/corten.js",
  "crates/corten/src/agent.rs",
  "crates/corten/src/answer.rs",
  "crates/corten/src/api.rs",
  "crates/corten/src/app.rs",
  "crates/corten/src/assets.rs",
  "crates/corten/src/cache.rs",
  "crates/corten/src/client.rs",
  "crates/corten/src/form.rs",
  "crates/corten/src/form/de.rs",
  "crates/corten/src/form/number.rs",
  "crates/corten/src/form/upload.rs",
  "crates/corten/src/form/upload/tests.rs",
  "crates/corten/src/form/zone.rs",
  "crates/corten/src/h1.rs",
  "crates/corten/src/h1/head.rs",
  "crates/corten/src/i18n/cases.tsv",
  "crates/corten/src/i18n/local.rs",
  "crates/corten/src/json.rs",
  "crates/corten/src/json/read.rs",
  "crates/corten/src/json/schema.rs",
  "crates/corten/src/log.rs",
  "crates/corten/src/page.rs",
  "crates/corten/src/route.rs",
  "crates/corten/src/router.rs",
  "crates/corten/src/script.rs",
  "crates/corten/src/script/tests.rs",
  "crates/corten/src/security.rs",
  "crates/corten/src/security/violations.rs",
  "crates/corten/src/testing.rs",
  "crates/corten/src/tests/actions.rs",
  "crates/corten/src/tests/api.rs",
  "crates/corten/src/tests/app.rs",
  "crates/corten/src/tests/assets.rs",
  "crates/corten/src/tests/bodies.rs",
  "crates/corten/src/tests/cache.rs",
  "crates/corten/src/tests/caller.rs",
  "crates/corten/src/tests/forms.rs",
  "crates/corten/src/tests/h1.rs",
  "crates/corten/src/tests/h1_body.rs",
  "crates/corten/src/tests/h1_compare.rs",
  "crates/corten/src/tests/h1_fuzz.rs",
  "crates/corten/src/tests/h1_outcomes.rs",
  "crates/corten/src/tests/h1_switch.rs",
  "crates/corten/src/tests/logging.rs",
  "crates/corten/src/tests/mcp_apps.rs",
  "crates/corten/src/tests/mod.rs",
  "crates/corten/src/tests/pages.rs",
  "crates/corten/src/tests/security.rs",
  "crates/corten/src/tests/server.rs",
  "crates/corten/src/tests/time.rs",
  "crates/corten/src/tests/unstaged.rs",
  "crates/corten/src/types.rs",
  "crates/corten/src/view.rs",
  "crates/corten/src/watch.rs",
  "crates/corten/tests/connection_info.rs",
  "crates/corten/tests/derived_deserialize.rs",
  "crates/corten/tests/dispatch.rs",
  "crates/corten/tests/http1_default.rs",
  "crates/corten/tests/kept_body.rs",
  "crates/corten/tests/kept_memory.rs",
  "crates/corten/tests/serve.rs",
  "crates/corten/tests/shutdown.rs",
  "crates/corten/tests/signal.rs",
  "crates/corten/tests/slow_download.rs",
  "docs/design.md",
  "docs/guide/app.md",
  "docs/guide/deploy.md",
  "docs/guide/getting-started.md",
  "docs/guide/kit.md",
  "docs/guide/requests-and-forms.md",
  "docs/guide/scripts.md",
  "docs/guide/type-safety.md",
]);
