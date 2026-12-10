import { randomUUID } from "node:crypto";
import { once } from "node:events";
import { connect, createServer } from "node:net";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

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
  let admitted = false;
  const peer = connect(path);
  peer.on("error", () => peer.destroy());
  peer.once("close", () => process.exit(admitted ? 0 : 1));
  const deadline = setTimeout(() => process.exit(1), 5000);
  const [ack] = await once(peer, "data");
  if (ack.toString() !== "1") process.exit(1);
  admitted = true;
  clearTimeout(deadline);
}

const server = fileURLToPath(new URL("./server.mjs", import.meta.url));
if (process.argv[1] && resolve(process.argv[1]) === server) {
  await exitOnOwnerClose(process.env.CORTEN_NEXT_FIXTURE_OWNER);
}
