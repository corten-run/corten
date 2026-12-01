import { get as httpGet } from "node:http";
import { get as httpsGet } from "node:https";

const utf8 = new TextDecoder();

// One request on Node's keep-alive Agent, without Fetch's retry of a reused 421.
export function readNativeRecord(href, { signal, headers, parse }) {
  const url = new URL(href);
  const get = url.protocol === "https:" ? httpsGet : httpGet;
  return new Promise((resolve, reject) => {
    let response, failure;
    const req = get(url, { signal, headers: { "accept-encoding": "identity", ...headers } }, (res) => {
      response = res;
      const status = res.statusCode;
      const ok = status >= 200 && status < 300;
      const chunks = [];
      res.on("error", (error) => { failure ??= error; });
      // Wait for completion or destruction of the reader, even on abort and HTTP errors.
      res.once("close", () => {
        try {
          signal?.throwIfAborted();
          if (status === 404) return resolve(null);
          if (!ok) throw new Error(`record API returned ${status}`);
          if (failure || !res.complete || !res.readableEnded)
            throw failure ?? new Error("Incomplete record response");
          resolve(parse(JSON.parse(utf8.decode(Buffer.concat(chunks)))));
        } catch (error) { reject(error); }
      });
      if (ok) res.on("data", (part) => chunks.push(part));
      else res.destroy();
    });
    req.on("error", (error) => {
      failure ??= error;
      response?.destroy();
    });
    req.once("close", () => {
      if (!response) reject(failure ?? new Error("Record request closed before headers"));
    });
  });
}
