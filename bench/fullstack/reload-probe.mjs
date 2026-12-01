import { performance } from "node:perf_hooks";

/**
 * Observe a warm dev server's edit in the tab that was already open. This is a host-clock
 * observation, including the write and Playwright's visibility polling, not a paint timestamp.
 * The caller owns a disposable source tree and supplies a synchronous save of a unique heading.
 * @param {import('@playwright/test').Page} page
 * @param {{before: string, after: string, save: () => void, timeoutMs: number}} edit
 */
export async function observeSave(page, { before, after, save, timeoutMs }) {
  if (!before || !after || before === after || !Number.isFinite(timeoutMs) || timeoutMs <= 0) {
    throw new Error("Save observation needs two distinct headings and a positive timeout");
  }
  const oldHeading = page.getByRole("heading", { name: before, exact: true });
  const newHeading = page.getByRole("heading", { name: after, exact: true });
  await oldHeading.waitFor({ state: "visible", timeout: timeoutMs });
  if (await newHeading.isVisible()) throw new Error("Edited heading was already visible before the save");
  const url = page.url();

  const start = performance.now();
  save();
  const remaining = timeoutMs - (performance.now() - start);
  if (remaining <= 0) throw new Error("Save observation deadline expired during the write");
  await newHeading.waitFor({ state: "visible", timeout: remaining });
  const elapsedMs = performance.now() - start;
  if (elapsedMs >= timeoutMs) throw new Error("Save observation deadline expired before visibility was recorded");
  if (page.url() !== url || await oldHeading.isVisible()) {
    throw new Error("The edit did not replace the heading on the original page");
  }
  return elapsedMs;
}
