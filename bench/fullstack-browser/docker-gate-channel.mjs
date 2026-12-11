

const browserSealMs = 5 * 60 * 1000;

const sealRequest = "browser-executable-seal", sealAck = "browser-executable-seal-ack";

const teardownRequest = "browser-teardown-slot", teardownAck = "browser-teardown-slot-ack";

let teardownSequence = 0;

export const browserDockerGateEnv = "CORTEN_BROWSER_DOCKER_GATE";

export const browserMonotonicMs = () => Number(process.hrtime.bigint() / 1000000n);

export const browserTeardownRefusal = "Browser Docker stopped-container observation unavailable";

export function requestBrowserTeardownSlot(task, container, { stop = false, channel = process, deadline = Infinity } = {}) {
  return new Promise((resolve, reject) => {
    const now = browserMonotonicMs(), cutoff = Math.min(now + 2000, deadline);
    if (cutoff <= now) { reject(new Error(browserTeardownRefusal)); return; }
    const id = ++teardownSequence;
    const refuse = () => finish();
    const timer = setTimeout(refuse, cutoff - now);
    function finish(message) {
      clearTimeout(timer); channel.off("message", ack); channel.off("disconnect", refuse);
      const now = browserMonotonicMs();
      if (message?.ok === true && now < cutoff && (!stop || Number.isSafeInteger(message.deadline) && now < message.deadline))
        resolve(message.deadline);
      else reject(new Error(browserTeardownRefusal));
    }
    function ack(message) { if (message?.type === teardownAck && message.id === id) finish(message); }
    channel.on("message", ack); channel.once("disconnect", refuse);
    try {
      if (!channel.connected || !validBrowserSeal(task, [], [container])) return refuse();
      channel.send({ type: teardownRequest, id, task, container, stop }, (error) => { if (error) refuse(); });
    } catch { refuse(); }
  });
}

export const browserSealRefusal = "Browser executable cleanup checkpoint unconfirmed";

export const browserSealTask = (task) => typeof task === "string" && /^browser-[a-f0-9]{8}-[a-f0-9]{3}$/.test(task);

export function validBrowserSeal(task, images, containers) {
  const ids = (values, max, format) => Array.isArray(values) && values.length <= max && new Set(values).size === values.length
    && [...values].every((id) => typeof id === "string" && format.test(id));
  return browserSealTask(task) && ids(images, 64, /^sha256:[a-f0-9]{64}$/) && ids(containers, 1024, /^[a-f0-9]{64}$/);
}

export function requestBrowserExecutableSeal(task, images, containers, channel = process, timeout = browserSealMs) {
  return new Promise((resolve, reject) => {
    const deadline = performance.now() + timeout;
    const refuse = () => finish(false);
    const timer = setTimeout(refuse, timeout);
    function finish(ok) {
      clearTimeout(timer); channel.off("message", ack); channel.off("disconnect", refuse);
      if (ok) resolve(); else reject(new Error(browserSealRefusal));
    }
    function ack(message) {
      if (message?.type === sealAck) finish(message.ok === true && performance.now() < deadline);
    }
    channel.on("message", ack); channel.once("disconnect", refuse);
    try {
      if (!channel.connected || !validBrowserSeal(task, images, containers)) return refuse();
      channel.send({ type: sealRequest, task, images, containers }, (error) => { if (error) refuse(); });
    } catch { refuse(); }
  });
}
