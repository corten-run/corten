// The app's MCP tools as `corten/host` reads and calls them. Empty here: the app's generated
// declarations (corten::types, `Types::tools`, types/app.d.ts) add each tool by its name, with the
// type its input reads and the type its output writes:
//
//   import { call } from "corten/host";
//   const set = await call("alerts.create", { id, email, target_price });
//
// Types only: no script imports this module, and the browser never loads it.
declare module "corten/tools" {
  export interface Tools {}
}
