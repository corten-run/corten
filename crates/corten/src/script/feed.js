// @ts-check
// A script that imports more from "corten" than the handlers runtime has, for the test of which
// runtime a page loads.
import { subscribe } from "corten";

export function follow() {
  console.log(typeof subscribe);
}
