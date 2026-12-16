import { readFileSync } from "node:fs";
import { marketplaceServer } from "../../../marketplace/upstream.mjs";

const hostname = "127.0.0.1";
const server = marketplaceServer(JSON.parse(readFileSync(process.env.MARKETPLACE_FIXTURE_PATH, "utf8")));
server.listen(0, hostname, () => console.log(`Marketplace fixture listening on ${hostname}:${server.address().port}`));
const stop = () => { server.close(); server.closeAllConnections(); };
process.on("SIGINT", stop);
process.on("SIGTERM", stop);
