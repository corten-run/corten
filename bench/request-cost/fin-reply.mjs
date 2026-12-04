// Valgrind's syscall log, not instrumentation in the counted program. The probe serves
// on thread 1, and the driver opens the next connection only after reading this reply.

/** Witness a complete request, peer EOF, and a later write on every accepted socket.
 * @param {Iterable<string> | AsyncIterable<string>} lines
 * @param {{ requestBytes: number, connections: number }} plan */
export async function checkFinReplies(lines, { requestBytes, connections }) {
  let accepted = 0;
  let socket;
  let received = 0;
  let eof = false;
  let replied = false;
  let pending;
  const finish = () => {
    if (!eof || !replied) throw new Error(`half-close trace lacks EOF followed by a reply on connection ${accepted}`);
  };
  for await (const line of lines) {
    const start = /^(SYSCALL\[\d+,1\]\(\d+\)) sys_(accept4?|recvfrom|writev?|sendto|sendmsg|close)\s*\(\s*(\d+)(?:,|\s*\))/.exec(line);
    if (start) {
      const [, id, kind, fd] = start;
      pending = undefined;
      if (kind === "accept" || kind === "accept4") pending = { id, event: "accept" };
      else if (Number(fd) === socket) {
        if (kind === "close") pending = { id, event: "close" };
        else if (kind === "recvfrom") {
          // An empty request to recvfrom is not EOF. Ignore peek and other modes too.
          if (/^\s*\S+,\s*[1-9]\d*,\s*0,\s*0x0,\s*0x0\s*\)/.test(line.slice(start[0].length))) pending = { id, event: "receive" };
        } else {
          // Order by the attempted send, not its success: even a would-block write
          // before EOF would mean the handler's reply did not wait for that EOF.
          if (!eof) throw new Error(`half-close trace attempted a write before EOF on connection ${accepted}`);
          pending = { id, event: "write" };
        }
      }
    }
    if (!pending || !line.startsWith(pending.id)) continue;
    const result = /--> (Success|Failure)\((0x[\da-f]+|\d+)\)/i.exec(line);
    if (!result) continue;
    const { event } = pending;
    pending = undefined;
    if (result[1] !== "Success") continue;
    const n = Number(result[2]);
    if (event === "accept") {
      if (accepted) finish();
      if (++accepted > connections) throw new Error(`half-close trace holds more than ${connections} connections`);
      socket = n;
      received = 0;
      eof = replied = false;
    } else if (event === "close") socket = undefined;
    else if (event === "write") replied ||= n > 0;
    else if (n === 0) {
      if (received !== requestBytes) throw new Error(`half-close trace read EOF before the complete request on connection ${accepted}`);
      eof = true;
    } else {
      received += n;
      if (eof || received > requestBytes) throw new Error(`half-close trace read unexpected request bytes on connection ${accepted}`);
    }
  }
  if (accepted !== connections) throw new Error(`half-close trace accepted ${accepted} of ${connections} connections`);
  finish();
  return { requestBytes, connections };
}
