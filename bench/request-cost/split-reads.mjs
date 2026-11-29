// Valgrind's own syscall log, not code in the counted program. The probe accepts one client
// and its serving thread reads the stream with recvfrom. Ignore EAGAIN and the final EOF.
/** @param {Iterable<string> | AsyncIterable<string>} lines @param {number[]} cuts cumulative, including the head's end @param {number} requests */
export async function checkSplitReads(lines, cuts, requests) {
  let call;
  let accepting = false;
  let socket;
  let at = 0;
  let cut = 0;
  let complete = 0;
  for await (const line of lines) {
    const start = /^(SYSCALL\[\d+,1\]\(\d+\)) sys_(accept4?|recvfrom)\s*\(\s*(\d+),/.exec(line);
    if (start) {
      accepting = start[2] !== "recvfrom";
      call = accepting || (Number(start[3]) === socket && /,\s*0,\s*0x0,\s*0x0\s*\)/.test(line)) ? start[1] : undefined;
    }
    if (!call || !line.startsWith(call)) continue;
    const result = /--> (Success|Failure)\((0x[\da-f]+|\d+)/i.exec(line);
    if (!result) continue; // An asynchronous syscall returns on a later line with the same ID.
    call = undefined;
    if (result[1] !== "Success") continue;
    if (accepting) {
      if (socket !== undefined) throw new Error("split trace holds more than one accepted connection");
      socket = Number(result[2]);
      continue;
    }
    at += Number(result[2]);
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
