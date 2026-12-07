// Send a fixed-length upload in three pieces. The interim answer shows that the app
// asked for the body; the read witness must then hold the tail behind the first byte.
import { socketEvents } from "./socket-events.mjs";
import { abandonedUpload, CONTINUE } from "./requests.mjs";

const interim = Buffer.from(CONTINUE);

/** @param {number} port */
export function discardPlan(port) {
  const { head, first, tail } = abandonedUpload(port, true);
  return { head: head.length, first: first.length, tail: tail.length };
}

/** Accept one exact interim answer before sending any upload bytes. Keep the same iterator
 * for the final answer. On a failing boundary, do not send any more of the request.
 * @param {AsyncIterator<Buffer>} stream */
export async function expectContinue(stream) {
  let seen = 0;
  while (seen < interim.length) {
    const { value: bytes, done } = await stream.next();
    if (done || !interim.subarray(seen, seen + bytes.length).equals(bytes)) throw new Error("not one exact 100 Continue before the upload");
    seen += bytes.length;
  }
  return Buffer.from(interim);
}

/** One interim answer after the head, then an isolated app byte, then bounded discard
 * reads up to the cap. Peer EOF must not have been what armed the quiet bound.
 * @param {Iterable<string> | AsyncIterable<string>} lines
 * @param {ReturnType<typeof discardPlan> & { connections: number }} plan */
export async function checkDiscardReads(lines, { head, first, tail, connections }) {
  const firstEnd = head + first, end = firstEnd + tail;
  /** @type {Map<number, { number: number, received: number, written: number }>} */
  const open = new Map();
  let accepted = 0;
  const fail = (/** @type {string} */ why, /** @type {number} */ number) => new Error(`upload discard trace ${why} on connection ${number}`);
  const finish = (/** @type {NonNullable<ReturnType<typeof open.get>>} */ socket) => {
    if (socket.received !== end || socket.written <= interim.length) throw fail("lacks a complete discard and later reply", socket.number);
  };
  for await (const { event, fd, size, limit } of socketEvents(lines, { overlapping: true })) {
    if (event === "accept") {
      if (++accepted > connections) throw fail("has an extra accept", accepted);
      if (open.has(fd)) throw fail("reused an open socket", accepted);
      open.set(fd, { number: accepted, received: 0, written: 0 });
      continue;
    }
    const socket = open.get(fd);
    if (!socket) throw new Error("upload discard trace used a socket it had not accepted");
    const { number, received, written } = socket;
    if (event === "writeAttempt") {
      const at = written < interim.length ? head : end;
      if (received !== at) throw fail(written < interim.length ? "attempted the interim reply before the head" : "attempted the final reply before the cap", number);
    } else if (event === "write") {
      socket.written += size;
      if (received === head && socket.written > interim.length) throw fail("wrote more than the interim reply before reading the body", number);
    } else if (event === "receive" || event === "receiveError") {
      if (event === "receiveError" && size !== 11) throw fail("read a fatal socket error during the discard", number);
      // Once discarding, even a would-block read must fit the remaining allowance.
      if (received > head && Number(limit) > Math.min(4096, end - received)) throw fail("read outside the bounded discard", number);
      if (event === "receiveError") continue;
      if (size === 0) {
        if (written <= interim.length) throw fail("saw EOF before the final reply", number);
      } else if (received < head) {
        if ((socket.received += size) > head) throw fail("read across the head cut", number);
      } else if (received === head) {
        if (written !== interim.length || size !== first) throw fail("lacks the separate app-byte read after the interim reply", number);
        socket.received += size;
      } else {
        if (size > Number(limit)) throw fail("read outside the bounded discard", number);
        socket.received += size;
      }
    } else if (event === "close") {
      finish(socket);
      open.delete(fd);
    }
  }
  if (accepted !== connections) throw new Error(`upload discard trace accepted ${accepted} of ${connections} connections`);
  for (const socket of open.values()) {
    finish(socket);
    throw fail("lacks a completed socket close", socket.number);
  }
  return { head, first, tail, connections };
}
