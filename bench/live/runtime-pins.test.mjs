import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

test('native Rust live images use the same reviewed production Rust toolchain', () => {
  const rust = 'rust:1.100.1-trixie@sha256:d8efef4176c256ac3b3a94cb964ce570e37906df5a818b4e8a0993a886b5932f';
  const runtime = 'debian:trixie-20261218-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979';
  for (const path of ['apps/corten/Dockerfile', 'apps/corten/Dockerfile.parity', 'apps/leptos/Dockerfile', 'apps/topcoat/Dockerfile']) {
    const dockerfile = readFileSync(new URL(path, import.meta.url), 'utf8');
    const inputs = [...dockerfile.matchAll(/^FROM (\S+)/gm)].map(match => match[1]);
    assert.equal(inputs[0], rust, path);
    assert.equal(inputs.at(-1), runtime, path);
    if (path !== 'apps/corten/Dockerfile') assert.ok(dockerfile.includes('--locked'), path);
  }
  const leptos = readFileSync(new URL('apps/leptos/Dockerfile', import.meta.url), 'utf8');
  assert.match(leptos, /cargo install cargo-leptos --version =0\.3\.12 --locked/);
  assert.ok(!leptos.includes('cargo-leptos-installer.sh'));
});
