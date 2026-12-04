import { socketEvents } from "./socket-events.mjs";

/** Witness a complete request, peer EOF, and a later write on every accepted socket.
 * @param {Iterable<string> | AsyncIterable<string>} lines
 * @param {{ requestBytes: number, connections: number }} plan */
export async function checkFinReplies(lines, { requestBytes, connections }) {
  let accepted = 0;
  let received = 0;
  let eof = false;
  let replied = false;
  const finish = () => {
    if (!eof || !replied) throw new Error(`half-close trace lacks EOF followed by a reply on connection ${accepted}`);
  };
  for await (const { event, size: n } of socketEvents(lines)) {
    if (event === "accept") {
      if (accepted) finish();
      if (++accepted > connections) throw new Error(`half-close trace holds more than ${connections} connections`);
      received = 0;
      eof = replied = false;
    } else if (event === "writeAttempt" && !eof) {
      // Even a would-block write before EOF would mean the reply did not wait for that EOF.
      throw new Error(`half-close trace attempted a write before EOF on connection ${accepted}`);
    } else if (event === "write") replied ||= n > 0;
    else if (event === "receive") {
      if (n === 0) {
        if (received !== requestBytes) throw new Error(`half-close trace read EOF before the complete request on connection ${accepted}`);
        eof = true;
      } else {
        received += n;
        if (eof || received > requestBytes) throw new Error(`half-close trace read unexpected request bytes on connection ${accepted}`);
      }
    }
  }
  if (accepted !== connections) throw new Error(`half-close trace accepted ${accepted} of ${connections} connections`);
  finish();
  return { requestBytes, connections };
}
