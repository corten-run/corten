// Valgrind's syscall log, not code in the counted program. The driver uses clients serially.
import { closeSync, openSync, readSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";

/** Decode reads of the accepted socket by the serving thread. A nonblocking miss or EOF adds no bytes.
 * @param {(() => void) | undefined} [onAccept] When absent, only one connection is expected. */
function socketReads(onAccept) {
  let call;
  let accepting = false;
  let socket;
  return (/** @type {string} */ line) => {
    const start = /^(SYSCALL\[\d+,1\]\(\d+\)) sys_(accept4?|recvfrom)\s*\(\s*(\d+),/.exec(line);
    if (start) {
      accepting = start[2] !== "recvfrom";
      call = accepting || (Number(start[3]) === socket && /,\s*0,\s*0x0,\s*0x0\s*\)/.test(line)) ? start[1] : undefined;
    }
    if (!call || !line.startsWith(call)) return 0;
    const result = /--> (Success|Failure)\((0x[\da-f]+|\d+)/i.exec(line);
    if (!result) return 0; // An asynchronous syscall returns on a later line with the same ID.
    call = undefined;
    if (result[1] !== "Success") return 0;
    if (!accepting) return Number(result[2]);
    if (!onAccept && socket !== undefined) throw new Error("split trace holds more than one accepted connection");
    onAccept?.();
    socket = Number(result[2]);
    return 0;
  };
}

/** Follow the live log between writes. A timer only retries a read of the log; it never releases a piece.
 * @param {string} path @param {boolean} [multiple] Follow serial accepts, keeping the cumulative byte count. */
export function followReads(path, multiple = false) {
  const fd = openSync(path, "r");
  const buffer = Buffer.alloc(32768);
  const read = socketReads(multiple ? () => {} : undefined);
  let partial = "";
  let received = 0;
  return {
    async through(/** @type {number} */ wanted, /** @type {number} */ patience) {
      const deadline = performance.now() + patience;
      while (received < wanted) {
        if (performance.now() >= deadline) throw new Error(`probe read ${received} bytes, expected ${wanted}`);
        const n = readSync(fd, buffer, 0, buffer.length, null);
        if (!n) { await sleep(1); continue; }
        const lines = (partial + buffer.toString("latin1", 0, n)).split("\n");
        partial = /** @type {string} */ (lines.pop());
        for (const line of lines) received += read(line);
      }
      if (received !== wanted) throw new Error(`probe read across the split at ${wanted}`);
    },
    close() { closeSync(fd); },
  };
}

/** Each newly accepted connection read the head separately, and a read that started in the
 * body brought the entire following request with it. The next accept cannot stand for a
 * missing tail on the previous connection, even when Linux reuses its descriptor.
 * @param {Iterable<string> | AsyncIterable<string>} lines
 * @param {{head: number, bodyEnd: number, end: number, connections: number}} bounds */
export async function checkPostReads(lines, { head, bodyEnd, end, connections }) {
  let at = 0;
  let accepted = 0;
  let sawHead = false;
  let start = -1;
  const starts = [];
  const done = () => {
    if (at !== end || start < 0) throw new Error(`post-body trace does not prove one read from the body through the tail of connection ${accepted}`);
    starts.push(start);
  };
  const read = socketReads(() => {
    if (accepted) done();
    if (++accepted > connections) throw new Error(`post-body trace holds more than ${connections} connections`);
    at = 0;
    sawHead = false;
    start = -1;
  });
  for await (const line of lines) {
    const size = read(line);
    const from = at;
    at += size;
    if ((!sawHead && at > head) || at > end) throw new Error(`post-body trace crosses the planned cut on connection ${accepted}`);
    if (at === end && from >= head && from < bodyEnd) start = from - head;
    if (at === head) sawHead = true;
  }
  if (accepted !== connections) throw new Error(`post-body trace accepted ${accepted} of ${connections} connections`);
  done();
  return { head, end, starts };
}

/** Independently compare every completed read to the planned cuts, including each final piece.
 * @param {Iterable<string> | AsyncIterable<string>} lines @param {number[]} cuts cumulative, including the head's end @param {number} requests */
export async function checkSplitReads(lines, cuts, requests) {
  const read = socketReads();
  let at = 0;
  let cut = 0;
  let complete = 0;
  for await (const line of lines) {
    at += read(line);
    const end = /** @type {number} */ (cuts[cut]);
    if (at > end) throw new Error(`probe read across the split at ${end} of request ${complete + 1} (through ${at})`);
    if (at !== end) continue;
    if (++cut === cuts.length) {
      complete++;
      at = cut = 0;
    }
  }
  if (at || cut || complete !== requests) throw new Error(`probe read boundaries verified for ${complete} of ${requests} requests`);
}
