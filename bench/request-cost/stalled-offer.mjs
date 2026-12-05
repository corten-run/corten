import { socketEvents } from "./socket-events.mjs";

export const OFFER_REPLIES = 16;

/** @param {number} port */
export function offerRequests(port) {
  return Buffer.from(Array.from({ length: OFFER_REPLIES }, (_, i) =>
    `GET /unstaged11?a=${i + 1} HTTP/1.1\r\nHost: localhost:${port}\r\n\r\n`).join(""));
}

/** Require a complete batch written only after the serving socket reads the client's FIN.
 * The probe's adapter makes the first attempted write pending before returning that FIN
 * as a read error. This trace proves the wire behavior, not entry to Conn::offer.
 * @param {Iterable<string> | AsyncIterable<string>} lines
 * @param {{ requestBytes: number, connections: number }} plan */
export async function checkOfferWrites(lines, { requestBytes, connections }) {
  let accepted = 0;
  /** @type {Map<number, { number: number, received: number, eof: boolean, attempted: boolean, wrote: boolean, shut: boolean }>} */
  const open = new Map();
  for await (const { event, fd, size, limit } of socketEvents(lines, { overlapping: true })) {
    if (event === "accept") {
      if (++accepted > connections) throw new Error("stalled offer trace has an extra accept");
      if (open.has(fd)) throw new Error("stalled offer trace reused a socket before closing it");
      open.set(fd, { number: accepted, received: 0, eof: false, attempted: false, wrote: false, shut: false });
      continue;
    }
    const socket = open.get(fd);
    if (!socket) throw new Error("stalled offer trace used a socket it had not accepted");
    const fail = (/** @type {string} */ why) => new Error(`stalled offer trace ${why} on connection ${socket.number}`);
    if (event === "receive") {
      if (socket.eof) throw fail("read again after EOF");
      if (size === 0) {
        if (socket.received !== requestBytes) throw fail("saw EOF before the whole batch");
        socket.eof = true;
      } else if (size > Number(limit) || (socket.received += size) > requestBytes) throw fail("read outside the planned batch");
    } else if (event === "receiveError" && size !== 11) throw fail("saw a kernel read error rather than EOF");
    else if (event === "writeAttempt") {
      if (!socket.eof || socket.attempted) throw fail("did not write the small batch once after EOF");
      socket.attempted = true;
    } else if (event === "write") {
      if (size <= 0) throw fail("wrote no reply bytes");
      socket.wrote = true;
    } else if (event === "shutdownWrite") {
      if (!socket.wrote || socket.shut) throw fail("did not shut its write side once after the reply");
      socket.shut = true;
    } else if (event === "close") {
      if (!socket.shut) throw fail("closed without the completed write-side shutdown");
      open.delete(fd);
    }
  }
  if (accepted !== connections) throw new Error(`stalled offer trace accepted ${accepted} of ${connections} connections`);
  for (const socket of open.values()) throw new Error(`stalled offer trace lacks a completed close on connection ${socket.number}`);
  return { requestBytes, connections };
}

/** The non-inlined production method, not the harness's transport or write syscall. Profiles
 * are from the serving thread and are written with uncompressed function names.
 * @param {string} profile */
export function offerCalls(profile) {
  let calls = 0;
  for (const match of profile.matchAll(/^cfn=(?:<corten::h1::Conn<[^\r\n]+>>|corten::h1::Conn(?:<[^\r\n]+>)?)::offer(?:'\d+)?\r?\ncalls=([1-9]\d*)\s/gm)) calls += Number(match[1]);
  return calls;
}
