// Local syscall ordering on the production Linux binary. Run with a compatible strace bundle.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { once } from 'node:events';
import { createServer } from 'node:http';
import { resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { records as catalogRecords } from '../../../../catalog/fixtures.mjs';
import { records as marketplaceRecords } from '../../../../marketplace/fixtures.mjs';

const [image, tracer] = process.argv.slice(2);
assert.ok(image && tracer, 'usage: node tests/json-terminal-http.mjs IMAGE STRACE_DIR');
const docker = (...args) => execFileSync('docker', args, { encoding: 'utf8', timeout: 30_000 }).trim();
const records = { catalog: catalogRecords(), marketplace: marketplaceRecords() };
const name = 'drogon-json-terminal-' + process.pid;
let requests = [], fault, containerId;
const upstream = createServer((req, res) => {
  requests.push(req.method + ' ' + req.url);
  const [, kind, , id] = req.url.split('/');
  if (fault === 'headers') return;
  const body = JSON.stringify(records[kind][id]);
  const headers = { 'content-type': 'application/json' };
  if (fault === 'length') headers['content-length'] = Buffer.byteLength(body) + 1;
  if (fault === 'chunked') headers['transfer-encoding'] = 'chunked';
  res.writeHead(200, headers);
  // All JSON bytes arrive, but not the last byte of this Content-Length or the final chunk.
  if (fault) res.write(body);
  else res.end(body);
});

try {
  upstream.listen(0, '0.0.0.0');
  await once(upstream, 'listening');
  const port = upstream.address().port;
  const started = docker('run', '-d', '--name', name, '--cpus', '1', '--memory', '1g',
    '--label', 'agent.owner=codex', '--label', 'agent.task=' + name,
    ...(process.platform === 'linux' ? ['--add-host', 'host.docker.internal:host-gateway'] : []),
    '-p', '127.0.0.1::8080', '-v', resolve(tracer) + ':/probe:ro', '-e', 'LD_LIBRARY_PATH=/probe',
    '-e', 'CATALOG_SOURCE=api', '-e', 'MARKETPLACE_SOURCE=api',
    '-e', 'API_BASE=http://host.docker.internal:' + port, '--entrypoint', '/probe/strace', image,
    '-f', '-yy', '-s', '128', '-o', '/proc/self/fd/1',
    '-e', 'trace=shutdown,write,writev,sendto,sendmsg,close', '/usr/bin/env', '-u', 'LD_LIBRARY_PATH', '/app/server');
  assert.match(started, /^[a-f0-9]{64}$/, 'docker run acknowledged a container ID');
  containerId = started;
  const base = 'http://127.0.0.1:' + docker('port', containerId, '8080/tcp').split(':').at(-1);
  let ready = false;
  for (let i = 0; i < 30 && !ready; i++) {
    try { ready = (await fetch(base + '/api/alerts', { signal: AbortSignal.timeout(500) })).ok; } catch { /* starting */ }
    if (!ready) await sleep(100);
  }
  assert.ok(ready, 'native server started under strace');
  const failures = [];
  let cursor = 0;
  for (const [kind, entries] of Object.entries(records)) {
    const id = Object.keys(entries)[0], path = '/' + kind + '/records/' + id;
    const read = () => fetch(base + '/api/' + kind + '/' + id, { signal: AbortSignal.timeout(15_000) });
    for (fault of ['headers', 'length', 'chunked']) {
      requests = [];
      const begin = performance.now();
      const response = await read();
      const elapsed = Math.round(performance.now() - begin);
      assert.equal(response.status, 504);
      assert.ok(elapsed >= 9500, 'received the ten-second upstream deadline, not an early 504');
      assert.match(response.headers.get('content-type'), /^application\/problem\+json(?:;|$)/);
      assert.deepEqual(await response.json(), { status: 504, title: 'Gateway Timeout' });
      assert.deepEqual(requests, ['GET ' + path], 'one exact upstream GET, no retry');
      const trace = docker('logs', containerId).split(/\r?\n/);
      const rows = trace.slice(cursor);
      cursor = trace.length;
      const reply = rows.findLastIndex(row => row.includes('HTTP/1.1 504') && / = [1-9]\d*$/.test(row));
      const sent = rows.findLastIndex((row, i) => i < reply && row.includes('GET ' + path + ' HTTP/1.1') && row.includes(':' + port + ']>'));
      const original = /\b(\d+<TCP:\[[^\]]+\]>)/.exec(rows[sent] ?? '')?.[1];
      assert.ok(original, 'observed the exact upstream GET socket');
      const endpoint = original.slice(original.indexOf('<'));
      const shutdown = rows.findIndex((row, i) => i > sent && row.includes(endpoint + ', SHUT_RDWR) = 0'));
      assert.ok(shutdown > sent && shutdown < reply, 'successful local shutdown before the 504 write');
      const alias = /\b(\d+<TCP:\[[^\]]+\]>)/.exec(rows[shutdown])?.[1];
      assert.ok(alias && alias !== original, 'observed a separate shutdown descriptor for the same socket');
      const closed = [original, alias].filter(fd =>
        rows.some((row, i) => i > shutdown && i < reply && row.includes('close(' + fd + ') = 0'))).length;
      console.log(kind + '/' + fault + ': 504 in ' + elapsed + ' ms, 1 upstream GET, ' + closed + '/2 local closes before reply');
      if (closed !== 2) failures.push(kind + '/' + fault);
    }
    fault = undefined;
    const recovery = await read();
    assert.equal(recovery.status, 200);
    assert.deepEqual(await recovery.json(), entries[id]);
  }
  assert.deepEqual(failures, [], 'both local upstream descriptors close before the 504 write');
} finally {
  try {
    if (containerId) docker('rm', '-f', '-v', containerId);
  } finally {
    const closed = new Promise(resolve => upstream.close(resolve));
    upstream.closeAllConnections();
    await closed;
  }
}
