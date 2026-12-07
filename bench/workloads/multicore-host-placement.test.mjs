import assert from "node:assert/strict";
import test from "node:test";
import { checkCatalogPlacement } from "./multicore/host-placement.mjs";

const root = "/sys/devices/system/cpu";
const masks = { housekeeping: "0-1", upstream: "2,3", generator: "4-23", application: "24-31" };
const cpuPath = cpu => `${root}/cpu${cpu}/topology/thread_siblings_list`;
function fixture({ online = "0-31", group = cpu => String(cpu), overrides = {} } = {}) {
  const files = Object.fromEntries(Array.from({ length: 32 }, (_, cpu) => [cpuPath(cpu), `${group(cpu)}\n`]));
  return path => {
    if (path === `${root}/online`) return `${online}\n`;
    assert.ok(Object.hasOwn(files, path), "unexpected topology read");
    return Object.hasOwn(overrides, path) ? overrides[path] : files[path];
  };
}

test("a 32-vCPU guest with no visible siblings keeps the entire app reserve", () => {
  const receipt = checkCatalogPlacement(masks, fixture());
  assert.equal(receipt.siblingGroups.length, 32);
  assert.deepEqual(receipt.roleCpus.upstream, [2, 3]);
  assert.deepEqual(receipt.applicationWidths, {
    1: [24], 2: [24, 25], 4: [24, 25, 26, 27], 8: [24, 25, 26, 27, 28, 29, 30, 31],
  });
  assert.equal(receipt.roleCpus.generator.length, 20);
});

test("visible siblings may share a role; the unused app siblings stay reserved", () => {
  const group = cpu => `${cpu - cpu % 2}-${cpu - cpu % 2 + 1}`;
  const receipt = checkCatalogPlacement(masks, fixture({ group }));
  assert.equal(receipt.siblingGroups.length, 16);
  assert.deepEqual(receipt.siblingGroups.at(-4), [24, 25]);
  assert.deepEqual(receipt.applicationWidths[1], [24]);
  assert.ok(!receipt.roleCpus.generator.includes(25));
});

test("nested masks follow observed CPU IDs rather than assuming a contiguous set", () => {
  const shifted = { ...masks, application: "40-47" };
  const read = fixture({ online: "0-23,40-47" });
  const receipt = checkCatalogPlacement(shifted, path => {
    const cpu = Number(path.match(/\/cpu(\d+)\//)?.[1]);
    return cpu >= 40 && cpu <= 47 ? `${cpu}\n` : read(path);
  });
  assert.deepEqual(receipt.applicationWidths[4], [40, 41, 42, 43]);
});

test("a consistent sibling pair crossing roles refuses", () => {
  const group = cpu => cpu === 1 || cpu === 24 ? "1,24" : String(cpu);
  assert.throws(() => checkCatalogPlacement(masks, fixture({ group })), /sibling group spans placement roles/);
});

test("CPU 0 and its visible siblings cannot be assigned to a workload", () => {
  const swapped = { ...masks, housekeeping: "2-3", upstream: "0-1" };
  const group = cpu => cpu <= 1 ? "0-1" : String(cpu);
  assert.throws(() => checkCatalogPlacement(swapped, fixture({ group })), /CPU 0 belongs to housekeeping/);
  assert.throws(() => checkCatalogPlacement(masks, fixture({
    group: cpu => cpu === 0 || cpu === 2 ? "0,2" : String(cpu),
  })), /sibling group spans placement roles/);
});

test("an incomplete or directionally inconsistent sibling map refuses", () => {
  for (const [value, error] of [["25", /absent from its own/], ["24,25", /observations disagree/],
    ["24,32", /not in the observed online set/], ["24-1", /invalid thread sibling CPU list/]]) {
    assert.throws(() => checkCatalogPlacement(masks, fixture({ overrides: { [cpuPath(24)]: value } })), error);
  }
});

test("an unreadable topology file does not fall back to a singleton", () => {
  const read = fixture();
  const failure = Object.assign(new Error("missing file"), { code: "ENOENT" });
  assert.throws(() => checkCatalogPlacement(masks, path => {
    if (path === cpuPath(24)) throw failure;
    return read(path);
  }), error => error === failure);
});

test("wrong role widths, overlap and an unmatched online set refuse", () => {
  assert.throws(() => checkCatalogPlacement({ ...masks, application: "24-30" }, fixture()), /wrong application CPU count/);
  assert.throws(() => checkCatalogPlacement({ ...masks, application: "23-30" }, fixture()), /CPU roles overlap/);
  assert.throws(() => checkCatalogPlacement(masks, fixture({ online: "0-30,32" })), /cover the exact online CPU set/);
});

test("changing topology between observations refuses", () => {
  const read = fixture();
  let n = 0;
  assert.throws(() => checkCatalogPlacement(masks, path =>
    path === cpuPath(0) && ++n === 2 ? "0,1" : read(path)), /sibling observations changed/);
  n = 0;
  assert.throws(() => checkCatalogPlacement(masks, path =>
    path === `${root}/online` && ++n === 2 ? "0-30" : read(path)), /online CPU set changed/);
});
