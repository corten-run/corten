// Also used by the example smokes. Importing this module must not start a watchdog.
export class DriverTimeout extends Error {}

// A guarded Playwright call starts before its promise reaches the named step.
// Let that step name the existing timer, without restarting it or affecting
// simultaneous calls. Different budgets still race independently.
const guardTimers = new WeakMap();

/**
 * Settles as `work` does, or rejects with `what` once `ms` have passed. `work` is left to end on
 * its own (closing its page ends it); a rejection it brings later is already handled here.
 * @template T @param {number} ms @param {string} what @param {Promise<T>} work @returns {Promise<T>}
 */
export const within = (ms, what, work) => {
  const guard = guardTimers.get(work);
  if (guard?.ms === ms) {
    guard.what = what;
    guardTimers.delete(work);
    return work;
  }
  return timed({ ms, what }, work);
};

/** @template T @param {number} ms @param {string} what @param {Promise<T>} work
 * @param {(error: Error) => void} fail @param {() => void} settled */
export function guardedStep(ms, what, work, fail, settled) {
  const guard = { ms, what };
  const result = timed(guard, work, fail).finally(settled);
  guardTimers.set(result, guard);
  return result;
}

/** @template T @param {{ ms: number, what: string }} deadline @param {Promise<T>} work
 * @param {(error: Error) => void} [onTimeout] */
function timed(deadline, work, onTimeout) {
  /** @type {ReturnType<typeof setTimeout> | undefined} */
  let timer;
  const late = new Promise((_, reject) => (timer = setTimeout(() => {
    const error = new DriverTimeout(deadline.what);
    onTimeout?.(error);
    reject(error);
  }, deadline.ms)));
  return /** @type {Promise<T>} */ (Promise.race([work, late])).finally(() => clearTimeout(timer));
}

/** Playwright has no timeout for interception updates or init-script registration.
 * @template T @param {string} what @param {Promise<T>} work @param {number} [ms] */
export const driverStep = (what, work, ms = 5000) => within(ms, `${what} timed out after ${ms} ms`, work);

/** Cleanup must not replace the error that caused it to run.
 * @template T @param {() => Promise<T>} run @param {() => Promise<void>} cleanup */
export async function withCleanup(run, cleanup) {
  let failure;
  try {
    return await run();
  } catch (error) {
    failure = { error };
    throw error;
  } finally {
    try {
      await cleanup();
    } catch (error) {
      if (!failure) throw error;
      if (error !== failure.error) console.error("smoke cleanup:", error);
    }
  }
}
