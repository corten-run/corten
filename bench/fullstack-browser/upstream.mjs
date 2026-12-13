import { readFileSync } from "node:fs";
import { createServer } from "node:http";

const records = JSON.parse(readFileSync(process.argv[2], "utf8"));
createServer((request, response) => {
  const match = /^\/marketplace\/records\/(item_\d+)$/.exec(new URL(request.url, "http://upstream").pathname);
  const record = request.method === "GET" && match && records[match[1]];
  response.writeHead(record ? 200 : 404, { "content-type": "application/json", "cache-control": "no-store" });
  response.end(JSON.stringify(record || { error: "not found" }));
}).listen(8080, "0.0.0.0");
