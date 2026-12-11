import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { cpuRanges } from "../isolated/native-roles.mjs";

const cpuRoot = "/sys/devices/system/cpu";
const roleWidths = { housekeeping: 2, upstream: 2, generator: 20, application: 8 };
const widths = [1, 2, 4, 8];

function cpuList(value, label) {
  assert.ok(typeof value === "string" && value.length <= 512, `invalid ${label} CPU list`);
  let ranges;
  try {
    ranges = cpuRanges(value);
  } catch {
    assert.fail(`invalid ${label} CPU list`);
  }
  assert.ok(ranges.at(-1)[1] < 4096, `invalid ${label} CPU ID`);
  return ranges.flatMap(([start, end]) => Array.from({ length: end - start + 1 }, (_, i) => start + i));
}

// This checks the Linux guest's view. It cannot establish the host's physical core layout.
export function checkCatalogPlacement(masks, read = path => readFileSync(path, "utf8")) {
  const roles = Object.keys(roleWidths);
  assert.deepEqual(Object.keys(masks).sort(), [...roles].sort(), "unexpected or missing placement role");
  const cpus = Object.fromEntries(roles.map(role => [role, cpuList(masks[role], role)]));
  const byCpu = new Map();
  for (const role of roles) {
    assert.equal(cpus[role].length, roleWidths[role], `wrong ${role} CPU count`);
    for (const cpu of cpus[role]) {
      assert.ok(!byCpu.has(cpu), "placement CPU roles overlap");
      byCpu.set(cpu, role);
    }
  }
  assert.equal(byCpu.get(0), "housekeeping", "CPU 0 belongs to housekeeping");
  const expectedOnline = [...byCpu.keys()].sort((a, b) => a - b);
  const online = () => cpuList(read(`${cpuRoot}/online`), "online");
  assert.deepEqual(online(), expectedOnline, "placement must cover the exact online CPU set");
  const readSiblings = () => expectedOnline.map(cpu =>
    cpuList(read(`${cpuRoot}/cpu${cpu}/topology/thread_siblings_list`), "thread sibling"));
  const siblings = readSiblings();
  assert.deepEqual(readSiblings(), siblings, "CPU sibling observations changed");
  assert.deepEqual(online(), expectedOnline, "online CPU set changed");
  const bySibling = new Map(expectedOnline.map((cpu, i) => [cpu, siblings[i]]));
  for (const [cpu, group] of bySibling) {
    assert.ok(group.includes(cpu), "CPU absent from its own sibling group");
    for (const sibling of group) {
      assert.ok(bySibling.has(sibling), "CPU sibling is not in the observed online set");
      assert.deepEqual(bySibling.get(sibling), group, "CPU sibling observations disagree");
      assert.equal(byCpu.get(sibling), byCpu.get(cpu), "CPU sibling group spans placement roles");
    }
  }
  return {
    roleCpus: cpus,
    siblingGroups: siblings.filter((group, i) => group[0] === expectedOnline[i]),
    applicationWidths: Object.fromEntries(widths.map(width => [width, cpus.application.slice(0, width)])),
  };
}

if (import.meta.main) {
  try {
    const args = process.argv.slice(2);
    assert.ok(process.platform === "linux" && args.length === 4,
      "use on the Linux guest: node host-placement.mjs <housekeeping> <upstream> <generator> <application-reserve>");
    console.log(JSON.stringify(checkCatalogPlacement(Object.fromEntries(
      Object.keys(roleWidths).map((role, index) => [role, args[index]])))));
  } catch (error) {
    console.error(error.code === "ERR_ASSERTION"
      ? error.message.split("\n")[0] : "Linux CPU topology could not be read");
    process.exitCode = 1;
  }
}
