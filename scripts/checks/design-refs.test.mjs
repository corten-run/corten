import { after, before, test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { cited, references, unresolved } from "./design-refs.mjs";
import { fixtureGitEnv } from "../lib/fixture-git.mjs";

/** Git's environment for the fixture: the caller's GIT_DIR and the like would choose another repository. */
const env = fixtureGitEnv();
const git = (/** @type {string} */ cwd, /** @type {string[]} */ args) =>
  execFileSync("git", ["-c", "user.name=test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false", ...args], {
    cwd,
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
    env,
  }).trim();
/** A commit on the tree of HEAD, its parent, made by no branch. @param {string} repo @param {string} message */
const loose = (repo, message) => git(repo, ["commit-tree", "HEAD^{tree}", "-p", "HEAD", "-m", message]);

let dir = "";
let repo = "";
/** HEAD's parent, on HEAD's history. */
let first = "";
/** A file's object, not a commit. */
let blob = "";
/** A commit the clone has, kept only by a branch HEAD is not on. */
let side = "";
/** A commit the clone has, kept only by an evidence tag. */
let kept = "";
// A commit of another clone, which this one lacks.
const lacking = "7cea497078ee016952f6c8d02bb00e06144baf04";

before(() => {
  dir = mkdtempSync(join(tmpdir(), "design-refs-"));
  // Two commits, so a clone of the last one alone is shallow.
  repo = join(dir, "repo");
  git(dir, ["init", "-q", repo]);
  writeFileSync(join(repo, "a.md"), "one\n");
  git(repo, ["add", "a.md"]);
  git(repo, ["commit", "-q", "-m", "one"]);
  first = git(repo, ["rev-parse", "HEAD"]);
  writeFileSync(join(repo, "a.md"), "two\n");
  git(repo, ["commit", "-q", "-am", "two"]);
  blob = git(repo, ["rev-parse", "HEAD:a.md"]);
  side = loose(repo, "side");
  git(repo, ["branch", "side", side]);
  kept = loose(repo, "kept");
  git(repo, ["tag", "-a", `evidence/${kept.slice(0, 8)}`, "-m", "backs a number", kept]);
});
after(() => {
  if (dir) rmSync(dir, { recursive: true, force: true });
});

test("a Choice citation must name its file, anchor and number, even from another Choice", () => {
  const root = join(dir, "citations");
  mkdirSync(join(root, "docs/design"), { recursive: true });
  const index = ["Choices", "Rules", "Limits"].map((section) => {
    const kind = section.slice(0, -1).toLowerCase();
    const rows = [1, 2, 3, 4, 5].map((n) => `${n}. <a id="${kind}-item-${n}"></a>**Title.**`);
    return "## " + section + "\n" + rows.join("\n");
  }).join("\n");
  writeFileSync(join(root, "docs/design.md"), index.replace('choice-item-1"></a>**Title.**', '$& <a id="detail"></a>'));
  const check = (/** @type {string} */ text, file = "docs/design/002-item-2.md") => {
    writeFileSync(join(root, file), text);
    return references(root, [file]).problems.join("\n");
  };
  const file = "001-item-1.md";
  writeFileSync(join(root, "docs/design", file), '# Title\n\n<a id="detail"></a>\n\n## More here\n');
  const url = "https://github.com/corten-run/corten/blob/main/docs/design/" + file;
  assert.equal(check(`[Choice 1](${file}) [Rule 1](../design.md#rule-item-1) [Limit 1](../design.md#limit-item-1)`), "");
  assert.equal(check(`[Choice 1](${file}#detail)`), "");
  assert.equal(check(`/// [Choice 1](${url})`, "lib.rs"), "");
  assert.equal(check(`// docs/design/${file}`, "lib.rs"), "");
  assert.match(check(`[Choice 2](${file})`), /but its choice/);
  assert.match(check(`[Choice 2](${file}#detail)`), /but its choice/);
  assert.match(check(`[Choice 2](${url})`, "lib.rs"), /but its choice/);
  assert.match(check(`[Choice 1](${url.replace("001-", "002-")})`), /not an indexed Choice/);
  const legacy = "design.md" + "#choice-item-1";
  assert.match(check(`[Choice 1](../${legacy})`), /links to the index/);
  assert.match(check(`// docs/${legacy}`, "lib.rs"), /links to the index/);
  assert.match(check(`docs/${legacy}`, "output.snap"), /links to the index/);
  assert.match(check(`[Choice 1](../${file})`), /not an indexed Choice/);
  assert.match(check("[Choice 1](01-item-1.md)"), /not an indexed Choice/);
  assert.match(check("// docs/design/01-item-1.md", "lib.rs"), /not an indexed Choice/);
  for (const bad of ["item-1.md", "001-item-1", "item-1", "nested/001-item-1.md"]) {
    assert.match(check(`// docs/design/${bad}`, "lib.rs"), /not an indexed Choice/);
  }
  for (const path of [`docs/design/${file}`, url]) {
    assert.equal(check(`// ${path}#detail. See ${path}#more-here.`, "lib.rs"), "");
    assert.match(check(`// ${path}#absent`, "lib.rs"), /no #absent/);
    assert.match(check(`/// [Choice 1](${path}#absent)`, "lib.rs"), /no #absent/);
  }
  assert.match(check("// docs/design.md#detail", "lib.rs"), /docs\/design\/001-item-1\.md#detail/);
  assert.match(check("[detail](../design.md#detail)"), /docs\/design\/001-item-1\.md#detail/);
  for (const bad of [`[Choice 1](${file}#choice-item-1)`, `[Choice 1](${url}#choice-item-1)`, `docs/design/${file}#choice-item-1`]) {
    assert.match(check(bad), /redundant Choice fragment/);
  }
  assert.match(check(`[design\nChoice 1](${file})`), /wraps over two lines/);
  assert.match(check(`[Choice 1](${file}) and Choice 2`), /without its link/);
  mkdirSync(join(root, "docs/changelog"));
  const archive = "docs/changelog/1.2.3.md";
  const old = "https://github.com/corten-run/corten/blob/main/docs/" + legacy;
  assert.equal(check(`[Choice 1](${old.replace("/main/", "/v1.2.3/")})`, archive), "");
  assert.match(check(`[Choice 1](${old})`, archive), /links to the index/);
  assert.match(check(`[see](../${legacy})`, archive), /links to the index/);
  assert.match(check(`[see](${old.replace("/main/", "/v1.2.3/")})`, "README.md"), /links to the index/);
  assert.match(check(`[Choice 2](../design/${file})`, archive), /but its choice/);
});

test("a code span of 7 to 40 hex digits alone is a cited commit, with its line", () => {
  const text = "Last checked: 2026-11-04, on `a398ea95`;\n`efa7503b` against `2293663a`.\n";
  assert.deepEqual(cited(text), [
    { line: 1, sha: "a398ea95" },
    { line: 2, sha: "efa7503b" },
    { line: 2, sha: "2293663a" },
  ]);
  // Another repository's commit, too few digits, capitals, other characters and too many.
  const not = "`chase-sets/chase-sets@162ed0c298` `a398ea` `A398EA95` `0x398ea95` `a398ea95 x` `" + "a".repeat(41) + "`";
  assert.deepEqual(cited(not), []);
  // Corten's own commit written as a repository's is read, in any case, to be refused.
  assert.deepEqual(cited("`corten-run/corten@a398ea95` `Corten-Run/Corten@A398EA95`"), [
    { line: 1, sha: "a398ea95", as: "corten-run/corten" },
    { line: 1, sha: "a398ea95", as: "Corten-Run/Corten" },
  ]);
  // Decimal digits alone can be a commit's short name.
  assert.deepEqual(cited("at `76247120`"), [{ line: 1, sha: "76247120" }]);
});

test("a cited commit on HEAD's history or kept by an evidence tag passes, by any length of its name", () => {
  const found = [
    { at: "docs/a.md:1", sha: first.slice(0, 8) },
    { at: "docs/a.md:2", sha: first },
    { at: "docs/a.md:3", sha: kept.slice(0, 7) },
  ];
  assert.deepEqual(unresolved(repo, found, env), []);
});

test("a cited commit not on HEAD's history or an evidence tag fails, though the clone may have it", () => {
  const found = unresolved(repo, [
    { at: "docs/a.md:1", sha: first.slice(0, 8) },
    { at: "docs/design.md:1013", sha: lacking.slice(0, 8) },
    { at: "docs/a.md:5", sha: side.slice(0, 8) },
    { at: "README.md:7", sha: blob.slice(0, 10) },
  ], env);
  assert.deepEqual(found.slice(0, 3), [
    "docs/design.md:1013: `7cea4970` is not a commit on HEAD's history or under refs/tags/evidence/",
    `docs/a.md:5: \`${side.slice(0, 8)}\` is not a commit on HEAD's history or under refs/tags/evidence/`,
    `README.md:7: \`${blob.slice(0, 10)}\` is not a commit on HEAD's history or under refs/tags/evidence/`,
  ]);
  assert.equal(found.length, 4);
  assert.match(found[3], /git fetch https:\/\/github\.com\/corten-run\/corten\.git "\+refs\/tags\/evidence\/\*:refs\/tags\/evidence\/\*"/);
  assert.match(found[3], /merge main into a branch behind it/);
  assert.match(found[3], /Hex or a number that is not a commit is written without backticks/);
});

test("Corten's own commit written as a repository's fails, saying to write it alone", () => {
  assert.deepEqual(unresolved(repo, [{ at: "docs/a.md:2", sha: first.slice(0, 8), as: "corten-run/corten" }], env), [
    `docs/a.md:2: \`corten-run/corten@${first.slice(0, 8)}\` names Corten's own commit; write it as \`${first.slice(0, 8)}\`, so it is checked`,
  ]);
});

test("digits that start more than one reachable commit's name fail, asking for more of them", () => {
  // Evidence-tagged commits until two share a first digit: 17 always do, there being 16 digits.
  /** @type {Set<string>} */
  const firsts = new Set();
  let shared = "";
  for (let i = 0; !shared && i < 17; i += 1) {
    const sha = loose(repo, `ambiguous ${i}`);
    git(repo, ["tag", "-a", `evidence/ambiguous-${i}`, "-m", "backs nothing", sha]);
    if (firsts.has(sha[0] ?? "")) shared = sha[0] ?? "";
    firsts.add(sha[0] ?? "");
  }
  assert.deepEqual(unresolved(repo, [{ at: "docs/a.md:9", sha: shared }], env).map((p) => p.replace(/\d+ commits/, "N commits")), [
    `docs/a.md:9: \`${shared}\` starts the names of N commits; cite more of its digits`,
  ]);
});

test("a shallow clone fails once, saying to fetch the whole history and the evidence tags", () => {
  const shallow = join(dir, "shallow");
  git(dir, ["clone", "-q", "--depth", "1", pathToFileURL(repo).href, shallow]);
  const found = unresolved(shallow, [
    { at: "docs/a.md:1", sha: first.slice(0, 8) },
    { at: "docs/a.md:2", sha: lacking.slice(0, 8) },
  ], env);
  assert.equal(found.length, 1);
  assert.match(found[0], /cannot show the 2 citations of 2 commits/);
  assert.match(found[0], /shallow.*git fetch --unshallow https:\/\/github\.com\/corten-run\/corten\.git "\+refs\/tags\/evidence\/\*:refs\/tags\/evidence\/\*"/);
});
