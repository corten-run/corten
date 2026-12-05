import { CONTINUE } from "./abandoned-upload.mjs";
import { socketEvents } from "./socket-events.mjs";

/** @param {number} port */
export function resetUpload(port) {
  const head = Buffer.from(`POST /baseline11?a=1&b=2 HTTP/1.1\r\nHost: localhost:${port}\r\nContent-Type: text/plain\r\nContent-Length: 400\r\nExpect: 100-continue\r\n\r\n`);
  return { head, first: Buffer.from(" ") };
}

/** @param {number} port */
export function resetPlan(port) {
  const { head, first } = resetUpload(port);
  return { head: head.length, first: first.length };
}

/** Require a real Linux ECONNRESET, not EOF, on each still-incomplete request body.
 * @param {Iterable<string> | AsyncIterable<string>} lines
 * @param {ReturnType<typeof resetPlan> & { connections: number }} plan */
export async function checkBodyResets(lines, { head, first, connections }) {
  let accepted = 0;
  /** @type {Map<number, { number: number, received: number, written: number, reset: boolean }>} */
  const open = new Map();
  for await (const { event, fd, size, limit } of socketEvents(lines, { overlapping: true })) {
    if (event === "accept") {
      if (++accepted > connections) throw new Error("body reset trace has an extra accept");
      if (open.has(fd)) throw new Error("body reset trace reused a socket before closing it");
      open.set(fd, { number: accepted, received: 0, written: 0, reset: false });
      continue;
    }
    const socket = open.get(fd);
    if (!socket) throw new Error("body reset trace used a socket it had not accepted");
    const fail = (/** @type {string} */ why) => new Error(`body reset trace ${why} on connection ${socket.number}`);
    if (event === "writeAttempt") {
      if (socket.reset) throw fail("attempted a write after the reset");
      if (socket.received !== head || socket.written >= CONTINUE.length) throw fail("attempted a write outside the interim reply");
    } else if (event === "write") {
      if (socket.reset || (socket.written += size) > CONTINUE.length) throw fail("wrote more than the interim reply");
    } else if (event === "receive") {
      if (size === 0) throw fail("saw EOF instead of a reset");
      if (socket.reset || size > Number(limit)) throw fail("read outside the request prefix");
      if (socket.received < head) {
        if ((socket.received += size) > head) throw fail("read across the head cut");
      } else {
        if (socket.received !== head || socket.written !== CONTINUE.length || size !== first) {
          throw fail("did not read exactly the first upload byte after the interim reply");
        }
        socket.received += size;
      }
    } else if (event === "receiveError" && size !== 11) { // EAGAIN does not end the read.
      if (size !== 104 || socket.reset || socket.received !== head + first) {
        throw fail("did not read ECONNRESET after the first upload byte");
      }
      socket.reset = true;
    } else if (event === "close") {
      if (!socket.reset) throw fail("closed without reading the reset");
      open.delete(fd);
    }
  }
  if (accepted !== connections) throw new Error(`body reset trace accepted ${accepted} of ${connections} connections`);
  for (const socket of open.values()) throw new Error(`body reset trace lacks a completed socket close on connection ${socket.number}`);
  return { head, first, connections };
}
