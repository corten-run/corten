import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

test("standalone Rust record sources ship byte-identical pool implementations", () => {
  const pool = readFileSync(new URL("./native_pool.rs", import.meta.url));
  for (const app of ["axum-maud", "ntex"]) {
    const peer = readFileSync(new URL(`../fullstack/apps/${app}/src/native_pool.rs`, import.meta.url));
    assert.deepEqual(peer, pool, `${app} native pool differs from Corten's`);
  }
});
