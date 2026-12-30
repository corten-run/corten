import { isIPv6 } from "node:net";

// Change the version when the public selection or screen changes.
export const version = "placement-trend/6";

export const outside = /\.(?:body|headers|raw-headers|map(?:\.gz)?|perf\.tools\.log)$|\/(?:serve-[^/]+\.log|raw-[^/]+\.log|counts-[^/]+\.csv)$/;
export const target = /^run\/(?:previous-head\/)?[^/]+\/target-[^/]+\//;
// A part's copy of the commit it built last, which build.sh unpacks there with git archive. The
// files are public in Git at the commits the row names, so an export names the tree alone: no
// file of it, and no digest that would confirm a guess at a stray one.
export const source = /^run\/(?:previous-head\/)?(?:check-[^/]+|[^/]+-(?:pilot|gated))\/work\//;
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

// Never edit answers, plans or report inputs to make them pass.
const editable = /^(?:setup\.out|run\.out|run\/.+\/(?:[^/]+\.(?:log|env|out|map(?:\.gz)?)|host\.txt|server-env\.txt|resolved\.sh|args\.json|link-(?:head|base)\.json|cc))$/;
const address = /(?<![\d.])(?:\d{1,3}\.){3}\d{1,3}(?![\d.])/g;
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

export function check(text) {
  // A run starts after a non-word character, or after a label's colon ("peer:<v6>"); in
  // "std::fmt" the second colon follows a colon, so a Rust path does not start one. An address
  // after an underscore ("ip_<v6>") is still found from its own first colon.
  for (const { 0: run, index } of text.matchAll(/(?:(?<![\w:])|(?<=[a-z\d]:)(?=[\da-f]))[\da-f:]*:[\da-f:]*(?![\w:])/gi)) {
    // A Rust path after a generic, as in `<T>::add`, is not an address; a bare `::<hex>` names no host.
    if (text[index - 1] === ">" && /^::[a-f\d]{1,4}$/i.test(run)) continue;
    if (run.length > 1 && hasIPv6(run)) throw Error("unscreened IPv6 address");
  }
  for (const [reason, pattern] of refused) {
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
  check(text);
  // Whatever the patterns above know, the run's own directories never leave.
  for (const [root] of roots) {
    const encoded = encodeURIComponent(root);
    if (text.includes(root) || text.includes(encoded) || text.includes(encoded.replaceAll("%2F", "%2f")))
      throw Error("unscreened machine-local path");
  }
  return { text, reason: reasons.size ? "privacy: original replaced (" + [...reasons].sort().join("; ") + ")" : null };
}
