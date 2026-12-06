// Send a fixed-length upload in three pieces. The interim answer shows that the app
// asked for the body; the read witness must then hold the tail behind the first byte.
import { socketEvents } from "./socket-events.mjs";

export const CONTINUE = "HTTP/1.1 100 Continue\r\n\r\n";
const interim = Buffer.from(CONTINUE);
const DISCARD_CAP = 24 * 1024;

/** @param {number} port @param {boolean} atCap */
export function abandonedUpload(port, atCap) {
  const head = Buffer.from(`POST /discard HTTP/1.1\r\nHost: localhost:${port}\r\nContent-Length: 32768\r\nExpect: 100-continue\r\n\r\n`);
  const first = Buffer.from("x");
  const tail = Buffer.alloc(DISCARD_CAP - Number(!atCap), 0x79);
  return { head, first, tail };
}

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
  let accepted = 0, received = 0, written = 0;
  const fail = (/** @type {string} */ why) => new Error(`upload discard trace ${why} on connection ${accepted}`);
  const finish = () => {
    if (received !== end || written <= interim.length) throw fail("lacks a complete discard and later reply");
  };
  for await (const { event, size, limit } of socketEvents(lines)) {
    if (event === "accept") {
      if (accepted) finish();
      if (++accepted > connections) throw fail("has an extra accept");
      received = written = 0;
    } else if (event === "writeAttempt") {
      const at = written < interim.length ? head : end;
      if (received !== at) throw fail(written < interim.length ? "attempted the interim reply before the head" : "attempted the final reply before the cap");
    } else if (event === "write") {
      written += size;
      if (received === head && written > interim.length) throw fail("wrote more than the interim reply before reading the body");
    } else if (event === "receiveError" && size !== 11) { // EAGAIN leaves the read pending.
      throw fail("read a fatal socket error during the discard");
    } else if (event === "receive") {
      if (size === 0) {
        if (written <= interim.length) throw fail("saw EOF before the final reply");
      } else if (received < head) {
        if ((received += size) > head) throw fail("read across the head cut");
      } else if (received === head) {
        if (written !== interim.length || size !== first) throw fail("lacks the separate app-byte read after the interim reply");
        received += size;
      } else {
        const limitHere = Math.min(4096, end - received);
        if (size > Number(limit) || Number(limit) > limitHere) throw fail("read outside the bounded discard");
        received += size;
      }
    }
  }
  if (accepted !== connections) throw new Error(`upload discard trace accepted ${accepted} of ${connections} connections`);
  finish();
  return { head, first, tail, connections };
}
