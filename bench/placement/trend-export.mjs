// Export only. Never run a host script, Git or a release client.
import { createHash } from "node:crypto";
import { createWriteStream, lstatSync, mkdirSync, readFileSync, readdirSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { basename, dirname, join, resolve, sep } from "node:path";
import { pipeline } from "node:stream/promises";
import { isUtf8 } from "node:buffer";
import { createGzip, gunzipSync, gzipSync } from "node:zlib";
import * as rules from "./trend-screen.mjs";

const sha = bytes => createHash("sha256").update(bytes).digest("hex");
const manifest = "host-manifest.tsv";

function safe(path) {
  if (!path.split("/").every(s => /^[\w.+%-]+$/.test(s) && !s.endsWith(".") &&
      !/^(?:\.git|con|prn|aux|nul|com\d|lpt\d)(?:\.|$)/i.test(s))) throw Error("unsafe evidence path");
  rules.check(path);
}

// Never follow a directory link, even to check a digest.
function walk(root, builds) {
  const present = new Set();
  function visit(prefix) {
    for (const entry of readdirSync(join(root, prefix), { withFileTypes: true })) {
      const path = prefix + entry.name;
      safe(path);
      if (entry.isDirectory() && builds && rules.target.test(path + "/")) builds.add(path + "/");
      else if (entry.isDirectory()) visit(path + "/");
      else if (entry.isFile()) present.add(path);
      else throw Error("non-regular input");
    }
  }
  if (!lstatSync(root).isDirectory()) throw Error("expected a directory");
  visit("");
  return present;
}

// The private transfer lists even the binaries it doesn't bring back.
async function bundle(root, out) {
  const builds = new Set(), files = walk(root, builds);
  if (files.has(manifest) || !files.has("run/row.md")) throw Error("expected a finished host run");
  const rows = [...builds].map(path => "-\t-\t" + path);
  function* entries() {
    for (const path of [...files].sort()) {
      const bytes = readFileSync(join(root, path));
      rows.push([sha(bytes), bytes.length, path].join("\t"));
      if (!rules.compiled.test(path) && !rules.library.test(path)) yield [path, bytes];
    }
    yield [manifest, Buffer.from(rows.join("\n") + "\n")];
  }
  await archive(join(out, "host.tar.gz"), "host", entries());
  console.log("Private transfer only: host.tar.gz. Extract it and export the host directory.");
}

// Compare both ways: every receipt must arrive, and nothing unlisted may enter.
function inventory(root) {
  const present = walk(root);
  if (!present.delete(manifest)) throw Error("missing " + manifest);
  const bytes = readFileSync(join(root, manifest));
  const files = new Map(), builds = new Set(), seen = new Set();
  for (const line of bytes.toString().replace(/\n$/, "").split("\n")) {
    const [hash, size, raw, ...extra] = line.split("\t");
    const path = raw?.replace(/^\.\//, "");
    const build = path?.match(rules.target)?.[0];
    const directory = build && path === build && hash === "-" && size === "-";
    if (!path || extra.length || (!directory && (!/^[a-f0-9]{64}$/.test(hash) || !/^(0|[1-9]\d*)$/.test(size))))
      throw Error("invalid transfer manifest");
    safe(directory ? path.slice(0, -1) : path);
    if (seen.has(path.toLowerCase())) throw Error("duplicate manifest path");
    seen.add(path.toLowerCase());
    if (build) {
      builds.add(build);
      continue;
    }
    const omitted = rules.compiled.test(path) ? "compiled executable or object"
      : rules.library.test(path) ? "static archive" : null;
    const packed = present.delete(path);
    if (!packed && !omitted) throw Error("missing transfer file: " + path);
    files.set(path, { hash, size, packed, omitted });
  }
  if (present.size) throw Error("unlisted transfer file");
  function read(path) {
    const bytes = readFileSync(join(root, path));
    const file = files.get(path);
    if (bytes.length !== Number(file.size) || sha(bytes) !== file.hash) throw Error("digest or size mismatch: " + path);
    return bytes;
  }
  files.set(manifest, { hash: sha(bytes), size: bytes.length, omitted: "transfer manifest (not part of the run)" });
  return { files, builds, read };
}

function screen(path, bytes, roots) {
  if (rules.wrapper.test(path)) {
    const local = path === "drive.sh" && roots.some(([root]) => bytes.includes(root));
    return { reason: "operator wrapper or duplicate page (not part of the run)" + (local ? "; machine-local path" : "") };
  }
  if (!rules.receipt.test(path)) throw Error("unexpected top-level file");
  if (path.startsWith("run/") && !rules.receiptName.test(basename(path)))
    throw Error("unexpected run file: " + path);
  const compressed = path.endsWith(".map.gz");
  const data = compressed ? gunzipSync(bytes) : bytes;
  if (!isUtf8(data) || data.includes(0)) return { reason: "opaque binary file" };
  const text = data.toString();
  if (rules.probe.test(path) && /(?:\d{1,3}\.){3}\d{1,3}/.test(text)) return { reason: "privacy: IP address" };
  let result;
  try { result = rules.screen(path, text, roots); }
  catch (e) { throw Error(path + ": " + e.message); }
  return { reason: result.reason, bytes: compressed ? gzipSync(result.text, { level: 9 }) : Buffer.from(result.text) };
}

// Regular files only, ASCII paths, ustar, mode 0644, uid/gid and mtime zero.
// No host-specific tar flags, directory times or gzip filename.
function* tar(root, entries) {
  let blocks = [], size = 0;
  for (const [path, bytes] of entries) {
    const name = root + "/" + path;
    const slash = name.lastIndexOf("/");
    if (slash > 155 || name.length - slash - 1 > 100) throw Error("path too long for ustar: " + path);
    const header = Buffer.alloc(512);
    header.write(name.slice(slash + 1));
    header.write("0000644\0" + "0000000\0".repeat(2), 100);
    header.write(bytes.length.toString(8).padStart(11, "0"), 124);
    header.write("00000000000\0        0", 136);
    header.write("ustar\0" + "00", 257);
    header.write(name.slice(0, slash), 345);
    header.write(header.reduce((sum, b) => sum + b, 0).toString(8).padStart(6, "0") + "\0 ", 148);
    const padding = (512 - bytes.length % 512) % 512;
    blocks.push(header, bytes, Buffer.alloc(padding));
    size += 512 + bytes.length + padding;
    if (size >= 1024 * 1024) {
      yield Buffer.concat(blocks);
      blocks = [];
      size = 0;
    }
  }
  yield Buffer.concat([...blocks, Buffer.alloc(1024)]);
}

function archive(file, root, entries) {
  return pipeline(tar(root, entries), createGzip(), createWriteStream(file, { flags: "wx", mode: 0o600 }));
}

async function run(input, out, date) {
  const name = "trend-" + date, tag = "evidence/" + name, asset = name + ".tar.gz";
  const url = "https://github.com/corten-run/corten-evidence/releases/download/" + name + "/" + asset;
  const { files, builds, read } = inventory(input);
  for (const path of ["run/row.md", "run/plan.json", "run.exit", "started.utc", "ended.utc"])
    if (!files.has(path)) throw Error("missing run receipt: " + path);
  function receiptText(path) {
    const bytes = read(path);
    if (!isUtf8(bytes) || bytes.includes(0)) throw Error("invalid run receipt: " + path);
    return bytes.toString();
  }
  const row = receiptText("run/row.md");
  let plan;
  try { plan = JSON.parse(receiptText("run/plan.json")); }
  catch { throw Error("invalid run plan"); }
  const start = receiptText("started.utc").trim(), end = receiptText("ended.utc").trim();
  const exit = receiptText("run.exit").trim();
  if (plan?.name !== name || ![plan.base, plan.head].every(s => typeof s === "string" && /^[0-9a-f]{40}$/.test(s) && row.includes(s)) ||
      ![start, end].every(t => /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$/.test(t)) ||
      !row.includes("\n| " + date + " |") || !start.startsWith(date + "T") || !(Date.parse(end) >= Date.parse(start)) ||
      !/^[013]$/.test(exit)) throw Error("not a finished trend run for this date");
  const env = [...files.keys()].find(p => p.endsWith("/build-base.env") && !rules.source.test(p));
  const build = env ? read(env).toString() : "";
  const roots = [
    [build.match(/^CARGO_TARGET_DIR=(\/\S+)\/run\//m)?.[1], "[evidence directory]"],
    [build.match(/^PLACEMENT_KIT=(\/\S+)\/bench\/placement$/m)?.[1], "[checkout]"],
  ].filter(([path]) => path);

  const full = join(out, "export", name), git = join(out, "git", name);
  const hashes = new Map(), outside = [], omissions = new Map();
  const dirs = new Set();
  function write(path, data) {
    if (!dirs.has(dirname(path))) {
      mkdirSync(dirname(path), { recursive: true });
      dirs.add(dirname(path));
    }
    writeFileSync(path, data, { flag: "wx" });
  }
  function keep(path, data, raw = false) {
    write(join(full, path), data);
    const digest = sha(data);
    hashes.set(path, digest);
    if (raw) outside.push([digest, data.length, path].join("\t"));
    else write(join(git, path), data);
  }
  for (const path of builds) omissions.set(path, "-\t-\t" + path + "\tbuild directory");
  for (const path of [...files.keys()].sort()) {
    const tree = path.match(rules.source)?.[0];
    if (tree) {
      omissions.set(tree, "-\t-\t" + tree + "\tsource tree: in Git at a measured commit");
      continue;
    }
    const { hash, size, packed, omitted } = files.get(path);
    const original = packed && read(path);
    for (const [root] of roots) if (path.includes(root)) throw Error("unscreened machine-local path in a file name");
    const { reason, bytes } = omitted ? { reason: omitted } : screen(path, original, roots);
    // A replaced file's original digest would let anyone confirm a guess at what was masked.
    const masked = bytes || reason?.includes("machine-local path");
    if (reason) omissions.set(path, [masked ? "-" : hash, masked ? "-" : size, path, reason].join("\t"));
    if (bytes) keep(path, bytes, rules.outside.test(path));
  }
  const lines = (map, format) => [...map.keys()].sort().map(path => format(path, map.get(path)) + "\n").join("");
  keep("outside.tsv", ["sha256\tbytes\tpath", ...outside].join("\n") + "\n");
  const total = hashes.size + 4;
  const sums = lines(hashes, (path, hash) => hash + "  " + path);
  keep("files.sha256", sums);
  keep("omitted.tsv", "sha256\tbytes\tpath\treason\n" + lines(omissions, (_, line) => line));
  keep(".gitattributes", "* -text\n");

  const counts = `${total} files, ${total - outside.length} in Git, ${outside.length} archive-only, ${omissions.size} omission records`;
  const summary = `Placement trend ${date}: ${plan.head} against ${plan.base} (exit ${exit}).`;
  const readme = `# The trend's run of ${date}

${summary} Started ${start}, ended ${end}. The row from
\`node bench/placement/trend.mjs\` follows, including any previous-head reading.
Use the row, not the export's success, to judge the run.

${row.trim()}

Screen: \`${rules.version}\` in \`bench/placement/trend-screen.mjs\`. ${counts}.
The tag keeps the row, plans, reports, checks, summaries, receipts and logs.
The [full screened archive](${url}) adds the captures, turn and server logs,
counter CSVs and linker maps listed by hash, size and path
in \`outside.tsv\`. It is not the original host bundle.

\`omitted.tsv\` records omitted originals by digest and size, and screened
replacements by path and reason only (- marks a build or source directory or a replaced
file, whose original digest would confirm a guess at what was masked). Wrappers,
binaries and each part's \`work/\` tree are excluded; that tree is \`git archive\` of
a commit the row names. The screen masks the local paths, accounts, hosts,
mirrors and addresses it has rules for; any other form it recognizes stops the
export rather than being published.

After verifying and extracting the archive, run \`sha256sum -c files.sha256\`
inside \`${name}\`. It checks the screened files including \`outside.tsv\`, except this README, \`.gitattributes\`,
\`omitted.tsv\` and the checksum list itself.

To replay a part, copy its \`results/\`, restore \`probe/src/main.rs\` there from
\`bench/placement/example/probe/src/main.rs\` at the measured head, check its
digest against \`omitted.tsv\` and run \`node bench/placement/report.mjs\` on the copy.
Compare its report with the saved one.
`;
  write(join(full, "README.md"), readme + `\nSee ${tag} for the enclosing archive's digest and size.\n`);
  function* entries() {
    for (const path of [...hashes.keys(), "README.md"].sort()) yield [path, readFileSync(join(full, path))];
  }
  await archive(join(out, asset), name, entries());
  const bytes = readFileSync(join(out, asset));
  const receipt = `SHA-256: ${sha(bytes)} (${bytes.length} bytes)`;
  write(join(git, "README.md"), readme + `\n${receipt}\n`);
  write(join(out, "tag-message.txt"), `${summary}\n\nFull screened records: ${url}\n${receipt}\n`);
  write(join(out, "release-body.txt"), `${summary}\n\nScreened records for corten-run/corten tag ${tag}.\n${receipt}\n`);
  console.log(`${counts}\n${receipt}
From the output directory, after checking the export:
1. gh release create ${name} ${asset} -R corten-run/corten-evidence --notes-file release-body.txt
2. Download that asset and check its SHA-256 against tag-message.txt before tagging.
3. In a clean detached checkout of ${plan.head}, copy git/${name} to the root as ${name},
   git add -f ${name} (keeps ignored receipts), commit, then
   git tag -a ${tag} -F <output>/tag-message.txt
   git push origin refs/tags/${tag}
4. Open the row PR with run/row.md from the export.`);
}

try {
  const args = process.argv.slice(2), pack = args[0] === "--bundle";
  if (pack) args.shift();
  const [input, output, flag, date] = args;
  if (pack ? args.length !== 2 : args.length !== 4 || flag !== "--date" || !/^\d{4}-\d\d-\d\d$/.test(date) ||
      new Date(date).toISOString().slice(0, 10) !== date)
    throw Error("usage: node trend-export.mjs <unpacked host directory> <new output directory> --date YYYY-MM-DD\n" +
      "   or: node trend-export.mjs --bundle <finished host directory> <new private directory>");
  const out = join(realpathSync(dirname(resolve(output))), basename(resolve(output)));
  if ((out + sep).startsWith(realpathSync(input) + sep)) throw Error("output must be outside the input");
  mkdirSync(out, { mode: 0o700 });
  try { await (pack ? bundle(input, out) : run(input, out, date)); }
  catch (error) {
    rmSync(out, { recursive: true, force: true });
    throw error;
  }
} catch (e) {
  console.error("trend-export:", e.message);
  process.exitCode = 1;
}
