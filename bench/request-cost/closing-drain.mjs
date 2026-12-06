import { socketEvents } from "./socket-events.mjs";

/** Queue more than the initial read brings in, but less than the bounded closing drain.
 * @param {number} port */
export function closingPipeline(port) {
  const head = `GET /socket HTTP/1.1\r\nHost: localhost:${port}\r\nConnection: close\r\n\r\n`;
  const tail = `GET /socket HTTP/1.1\r\nHost: localhost:${port}\r\n\r\n`.repeat(128);
  return { head, tail };
}

/** @param {number} port */
export function closingDrainPlan(port) {
  const { head, tail } = closingPipeline(port);
  return { head: head.length, tail: tail.length };
}

/** The one verified reply must be followed by write-side shutdown, a successful direct
 * one-byte receive and the remaining tail through EOF. No bytes can arrive on a different
 * socket to fill in the missing part of a connection.
 * @param {Iterable<string> | AsyncIterable<string>} lines
 * @param {ReturnType<typeof closingDrainPlan> & { connections: number }} plan */
export async function checkClosingDrains(lines, { head, tail, connections }) {
  const end = head + tail;
  let accepted = 0;
  /** @type {Map<number, { number: number, received: number, wrote: boolean, shut: boolean, kernelByte: boolean, eof: boolean }>} */
  const open = new Map();
  for await (const { event, fd, size, limit } of socketEvents(lines, { overlapping: true })) {
    if (event === "accept") {
      if (++accepted > connections) throw new Error("closing drain trace has an extra accept");
      if (open.has(fd)) throw new Error("closing drain trace reused a socket before closing it");
      open.set(fd, { number: accepted, received: 0, wrote: false, shut: false, kernelByte: false, eof: false });
      continue;
    }
    const socket = open.get(fd);
    if (!socket) throw new Error("closing drain trace used a socket it had not accepted");
    const fail = (/** @type {string} */ why) => new Error(`closing drain trace ${why} on connection ${socket.number}`);
    if (event === "writeAttempt") {
      if (socket.shut) throw fail("attempted a write after shutdown");
      if (socket.received <= head) throw fail("attempted a reply before reading any queued bytes");
    } else if (event === "write") socket.wrote ||= size > 0;
    else if (event === "shutdownWrite") {
      if (!socket.wrote || socket.shut || socket.received >= end) throw fail("did not shut its write side after the reply and before draining");
      socket.shut = true;
    } else if (event === "receiveError" && size !== 11) { // EAGAIN is not a read failure.
      throw fail("read a fatal socket error instead of draining to EOF");
    } else if (event === "receive") {
      if (size === 0) {
        if (!socket.kernelByte || socket.received !== end || socket.eof) throw fail("saw EOF before draining the queued pipeline");
        socket.eof = true;
      } else {
        if (socket.eof || size > Number(limit) || socket.received + size > end) throw fail("read outside the planned pipeline");
        if (socket.shut && !socket.kernelByte) {
          if (limit !== 1 || size !== 1) throw fail("did not read one byte directly after shutdown");
          socket.kernelByte = true;
        } else if (socket.shut && Number(limit) > 4096) throw fail("read outside the bounded drain");
        socket.received += size;
      }
    } else if (event === "close") {
      if (!socket.eof) throw fail("closed before the drain reached EOF");
      open.delete(fd);
    }
  }
  if (accepted !== connections) throw new Error(`closing drain trace accepted ${accepted} of ${connections} connections`);
  for (const socket of open.values()) throw new Error(`closing drain trace lacks a completed socket close on connection ${socket.number}`);
  return { head, tail, connections };
}
