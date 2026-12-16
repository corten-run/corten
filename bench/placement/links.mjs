// links.mjs: the link order a placement varies with its pad, for the fixed PR classes whose name
// ends in "-shuffled" (docs/design.md#choice-placement-runs; README.md, Link order):
//   node links.mjs <workload seed> <pad>...   one line per pad: "<pad> <link seed>"
// A placement is a pad and a link order. The link order is LLD's own shuffle of the link's .text.*
// input sections, -Wl,--shuffle-sections=.text.*=<link seed>, which is reproducible from its seed
// (LLD's mt19937 drawn from that seed, on the captured link's same inputs). Each pad size takes a
// link seed of its own from the workload's seed and its size, so base and head linked with one pad
// share its link seed, and an A/A's two sides, which never share a pad, never share a link seed.
// LLD gives seed 0 a random seed and reads -1 (2^32 - 1) as "reverse the order", so a link seed is
// from 1 to 2^32 - 2. The first pad still lies first in .text: its symbol ordering file sorts the
// shuffled sections and puts the one section it names ahead of the rest. Plain .text sections (the
// C runtime's start files) do not match the pattern and keep their places.
import { createHash } from "node:crypto";
import { fileURLToPath } from "node:url";

/** The sections LLD shuffles: every .text.<name> input section, which is every Rust function's. */
export const SHUFFLE_GLOB = ".text.*";
/** The fixed PR classes' suffix that turns on a shuffled link order. */
export const SHUFFLED = "-shuffled";
export const shuffled = (k) => typeof k === "string" && k.endsWith(SHUFFLED);

/** The link seed of a pad of `pad` bytes in a workload whose plan seed is `seed`: 1 to 2^32 - 2. */
export function linkSeed(seed, pad) {
  if (!Number.isInteger(seed) || seed < 0 || !Number.isInteger(pad) || pad <= 0) throw new Error(`links: no link seed for seed ${seed} and pad ${pad}`);
  const x = createHash("sha256").update(`corten placement link order ${seed} ${pad}`).digest().readUInt32BE(0);
  return (x % 0xfffffffe) + 1;
}

/** Each pad of the lists with its link seed, in list order: [[pad, link seed], ...]. */
export const linkSeeds = (seed, ...lists) => lists.flat().map((pad) => [pad, linkSeed(seed, pad)]);

/** plan/link-seeds.txt: a line a pad, "<pad> <link seed>", in list order, and its SHA-256. */
export function seedsText(pairs) {
  const text = pairs.map(([pad, s]) => `${pad} ${s}\n`).join("");
  return { text, sha256: createHash("sha256").update(text).digest("hex") };
}

/** The linker argument that shuffles a link with a seed. */
export function shuffleArg(seed) {
  if (!/^[1-9][0-9]*$/.test(String(seed)) || Number(seed) > 0xfffffffe) throw new Error(`links: ${seed} is not a link seed (1 to ${0xfffffffe})`);
  return `-Wl,--shuffle-sections=${SHUFFLE_GLOB}=${seed}`;
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const [seed, ...pads] = process.argv.slice(2).map(Number);
  try {
    if (!pads.length) throw new Error("no pad");
    for (const [pad, s] of linkSeeds(seed, pads)) console.log(`${pad} ${s}`);
  } catch (e) { console.error(`${e.message}\nusage: node links.mjs <workload seed> <pad>...`); process.exit(2); }
}
