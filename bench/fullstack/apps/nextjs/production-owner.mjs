import { randomUUID } from "node:crypto";
import { once } from "node:events";
import { connect, createServer } from "node:net";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { isMainThread, parentPort, Worker, workerData } from "node:worker_threads";

// Own the server from the test process, not from npm or its lifecycle shell.
export async function startOwner() {
  const name = `next-owner-${randomUUID()}`;
  const path = process.platform === "win32" ? `\\\\.\\pipe\\${name}` : join(tmpdir(), name);
  const peers = new Set();
  let closing = false;
  const listener = createServer((peer) => {
    if (closing) { peer.destroy(); return; }
    peers.add(peer);
    peer.on("error", () => peer.destroy());
    peer.once("close", () => peers.delete(peer));
    peer.write("1");
  });
  listener.listen(path);
  await once(listener, "listening");
  return { path, close: async () => {
    closing = true;
    const closed = once(listener, "close", { signal: AbortSignal.timeout(1000) });
    listener.close();
    for (const peer of peers) peer.destroy();
    await closed;
  } };
}

// Never start the app if the original test owner is already gone. After it
// accepts us, disconnect is terminal even if both inherited pipes disappeared.
export async function exitOnOwnerClose(path) {
  const watcher = new Worker(new URL(import.meta.url), { execArgv: [], workerData: { nextFixtureOwner: path } });
  watcher.on("message", (message) => {
    if (message !== "ready") process.exit(message);
  });
  await once(watcher, "message");
}

async function watchOwner(path) {
  let admitted = false;
  const peer = connect(path);
  peer.on("error", () => peer.destroy());
  const deadline = setTimeout(() => peer.destroy(), 5000);
  peer.once("close", () => {
    clearTimeout(deadline);
    // The server may never run its next callback. This worker is in that
    // same process, so it can end it without resolving a possibly reused PID.
    setTimeout(() => process.kill(process.pid, "SIGKILL"), 200);
    parentPort.postMessage(admitted ? 0 : 1);
  });
  const [ack] = await once(peer, "data");
  if (ack.toString() !== "1") { peer.destroy(); return; }
  admitted = true;
  clearTimeout(deadline);
  parentPort.postMessage("ready");
}

const server = fileURLToPath(new URL("./server.mjs", import.meta.url));
if (!isMainThread && typeof workerData?.nextFixtureOwner === "string") {
  await watchOwner(workerData.nextFixtureOwner);
} else if (isMainThread && process.argv[1] && resolve(process.argv[1]) === server) {
  await exitOnOwnerClose(process.env.CORTEN_NEXT_FIXTURE_OWNER);
}
