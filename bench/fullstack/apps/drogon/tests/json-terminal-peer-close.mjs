// On the production Linux image, prove local close ordering on an ordinary upstream EOF.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { once } from 'node:events';
import { createServer } from 'node:http';
import { resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { records as catalogRecords } from '../../../../catalog/fixtures.mjs';
import { records as marketplaceRecords } from '../../../../marketplace/fixtures.mjs';

const [image, tracer] = process.argv.slice(2);
assert.ok(image && tracer, 'usage: node tests/json-terminal-peer-close.mjs IMAGE STRACE_DIR');
const docker = (...args) => execFileSync('docker', args, { encoding: 'utf8', timeout: 30_000 }).trim();
const name = 'drogon-json-peer-close-' + process.pid;
const requests = [];
let containerId;
const upstream = createServer(req => {
  requests.push(req.method + ' ' + req.url);
  req.socket.end();
});

try {
  upstream.listen(0, '0.0.0.0');
  await once(upstream, 'listening');
  const port = upstream.address().port;
  const started = docker('run', '-d', '--rm', '--name', name, '--cpus', '1', '--memory', '1g',
    '--label', 'agent.owner=codex', '--label', 'agent.task=i2412-drogon',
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
  for (const [kind, records] of [['catalog', catalogRecords()], ['marketplace', marketplaceRecords()]]) {
    const id = Object.keys(records)[0], path = '/' + kind + '/records/' + id;
    requests.length = 0;
    const response = await fetch(base + '/api/' + kind + '/' + id, { signal: AbortSignal.timeout(15_000) });
    assert.equal(response.status, 502);
    assert.match(response.headers.get('content-type'), /^application\/problem\+json(?:;|$)/);
    assert.deepEqual(await response.json(), { status: 502, title: 'Bad Gateway' });
    assert.deepEqual(requests, ['GET ' + path], 'one exact upstream GET, no retry');
    const trace = docker('logs', containerId).split(/\r?\n/);
    const rows = trace.slice(cursor);
    cursor = trace.length;
    const reply = rows.findIndex(row => row.includes('HTTP/1.1 502') && / = [1-9]\d*$/.test(row));
    const sent = rows.findIndex(row => row.includes('GET ' + path + ' HTTP/1.1') && row.includes(':' + port + ']>'));
    const descriptor = row => /\b(\d+<TCP:\[[^\]]+\]>)/.exec(row ?? '')?.[1];
    const original = descriptor(rows[sent]);
    assert.ok(original && reply > sent, 'observed the upstream GET and the local 502 write');
    const endpoint = original.slice(original.indexOf('<'));
    const shutdown = rows.findIndex((row, i) => i > sent && row.includes(endpoint + ', SHUT_RDWR) = 0'));
    const alias = descriptor(rows[shutdown]);
    assert.ok(shutdown < reply && alias && alias !== original, 'observed shutdown on the duplicate descriptor');
    const closes = [original, alias].map(fd =>
      rows.findIndex((row, i) => i > shutdown && row.includes('close(' + fd + ') = 0')));
    assert.ok(closes.every(i => i >= 0), 'observed both local descriptor closes');
    const before = closes.filter(i => i < reply).length;
    console.log(kind + '/peer-close: 502, 1 upstream GET, ' + before + '/2 local closes before reply');
    if (before !== 2) failures.push(kind);
  }
  assert.deepEqual(failures, [], 'both local upstream descriptors close before the 502 write');
} finally {
  try {
    if (containerId) docker('rm', '-f', containerId);
  } finally {
    const closed = new Promise(resolve => upstream.close(resolve));
    upstream.closeAllConnections();
    await closed;
  }
}
