// Send a fixed-length upload in three pieces. The interim answer shows that the app
// asked for the body; the read witness must then hold the tail behind the first byte.
const CONTINUE = Buffer.from("HTTP/1.1 100 Continue\r\n\r\n");
const DISCARD_CAP = 24 * 1024;

/** @param {number} port @param {boolean} atCap */
export function abandonedUpload(port, atCap) {
  const head = Buffer.from(`POST /discard HTTP/1.1\r\nHost: localhost:${port}\r\nContent-Length: 32768\r\nExpect: 100-continue\r\n\r\n`);
  const first = Buffer.from("x");
  const tail = Buffer.alloc(DISCARD_CAP - Number(!atCap), 0x79);
  return { head, first, tail };
}

/** Accept one exact interim answer before sending any upload bytes. Keep the same iterator
 * for the final answer. On a failing boundary, do not send any more of the request.
 * @param {AsyncIterator<Buffer>} stream */
export async function expectContinue(stream) {
  let seen = 0;
  while (seen < CONTINUE.length) {
    const { value: bytes, done } = await stream.next();
    if (done || !CONTINUE.subarray(seen, seen + bytes.length).equals(bytes)) throw new Error("not one exact 100 Continue before the upload");
    seen += bytes.length;
  }
  return CONTINUE;
}
