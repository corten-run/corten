// A record GET must not leave an upgraded upstream socket in the idle HTTP pool.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { once } from 'node:events';
import { Agent, createServer, get } from 'node:http';
import { resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { records as catalogRecords } from '../../../../catalog/fixtures.mjs';

const [image, tracer] = process.argv.slice(2);
assert.ok(image, 'usage: node tests/json-terminal-informational.mjs IMAGE [STRACE_DIR]');
const docker = (...args) => execFileSync('docker', args, { encoding: 'utf8', timeout: 30_000 }).trim();
const name = 'drogon-json-informational-' + process.pid;
const [id, record] = Object.entries(catalogRecords())[0];
const body = JSON.stringify(record);
const path = '/catalog/records/' + id;
const requests = [];
const sockets = new Set();
const agent = new Agent({ keepAlive: true, maxSockets: 1 });
let accepted = 0;
let containerId;
let upgraded;
const upstream = createServer((req, res) => {
  requests.push(req.method + ' ' + req.url);
  if (requests.length === 1) {
    upgraded = req.socket;
    upgraded.write('HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\nUpgrade: websocket\r\n\r\n');
  } else if (req.socket === upgraded) {
    upgraded.end();
  } else {
    res.writeHead(200, { 'Content-Type': 'application/json', 'Content-Length': Buffer.byteLength(body) });
    res.end(body);
  }
});
upstream.on('connection', socket => {
  accepted++;
  sockets.add(socket);
  socket.on('close', () => sockets.delete(socket));
});

function read(url) {
  return new Promise((resolve, reject) => {
    get(url, { agent, signal: AbortSignal.timeout(15_000) }, async response => {
      const { socket, statusCode } = response;
      try {
        const chunks = [];
        for await (const chunk of response) chunks.push(chunk);
        resolve({ socket, statusCode, body: JSON.parse(Buffer.concat(chunks).toString()) });
      } catch (error) {
        reject(error);
      }
    }).on('error', reject);
  });
}

try {
  upstream.listen(0, '0.0.0.0');
  await once(upstream, 'listening');
  const port = upstream.address().port;
  const started = docker('run', '-d', '--rm', '--name', name, '--cpus', '1', '--memory', '1g',
    '--label', 'agent.owner=codex', '--label', 'agent.task=i2412',
    ...(process.platform === 'linux' ? ['--add-host', 'host.docker.internal:host-gateway'] : []),
    '-p', '127.0.0.1::8080', '-e', 'CATALOG_SOURCE=api', '-e', 'MARKETPLACE_SOURCE=api',
    '-e', 'API_BASE=http://host.docker.internal:' + port,
    ...(tracer ? ['-v', resolve(tracer) + ':/probe:ro', '-e', 'LD_LIBRARY_PATH=/probe',
      '--entrypoint', '/probe/strace', image, '-f', '-yy', '-s', '128', '-o', '/proc/self/fd/1',
      '-e', 'trace=shutdown,write,writev,sendto,sendmsg,close', '/usr/bin/env', '-u', 'LD_LIBRARY_PATH', '/app/server'] : [image]));
  assert.match(started, /^[a-f0-9]{64}$/, 'docker run acknowledged a container ID');
  containerId = started;
  const base = 'http://127.0.0.1:' + docker('port', containerId, '8080/tcp').split(':').at(-1);
  let ready = false;
  for (let i = 0; i < 30 && !ready; i++) {
    try { ready = (await fetch(base + '/api/alerts', { signal: AbortSignal.timeout(500) })).ok; } catch { /* starting */ }
    if (!ready) await sleep(100);
  }
  assert.ok(ready, 'native server started');
  const url = base + '/api/catalog/' + id;
  const first = await read(url);
  assert.equal(first.statusCode, 502);
  assert.deepEqual(first.body, { status: 502, title: 'Bad Gateway' });
  const second = await read(url);
  assert.equal(second.socket, first.socket, 'both reads use the same downstream connection');
  assert.deepEqual(requests, ['GET ' + path, 'GET ' + path]);
  assert.equal(accepted, 2, 'the next GET must open a new upstream connection after a 101');
  assert.equal(second.statusCode, 200);
  assert.deepEqual(second.body, record);
  console.log('catalog/informational: 502 then 200, 2 upstream GETs on 2 accepted connections');
  if (tracer) {
    const rows = docker('logs', containerId).split(/\r?\n/);
    const reply = rows.findIndex(row => row.includes('HTTP/1.1 502') && / = [1-9]\d*$/.test(row));
    const sent = rows.findIndex(row => row.includes('GET ' + path + ' HTTP/1.1') && row.includes(':' + port + ']>'));
    const descriptor = row => /\b(\d+<TCP:\[[^\]]+\]>)/.exec(row ?? '')?.[1];
    const original = descriptor(rows[sent]);
    assert.ok(original && reply > sent, 'observed the upstream GET and the first 502 write');
    const endpoint = original.slice(original.indexOf('<'));
    const shutdown = rows.findIndex((row, i) => i > sent && row.includes(endpoint + ', SHUT_RDWR) = 0'));
    const alias = descriptor(rows[shutdown]);
    assert.ok(alias && alias !== original, 'observed shutdown on the duplicate descriptor');
    const closes = [original, alias].map(fd =>
      rows.findIndex((row, i) => i > shutdown && row.includes('close(' + fd + ') = 0')));
    assert.ok(closes.every(i => i >= 0), 'observed both local descriptor closes');
    const before = closes.filter(i => i < reply).length;
    console.log('catalog/informational: ' + before + '/2 local closes before first 502');
    assert.equal(before, 2, 'both local upstream descriptors close before the first 502 write');
  }
} finally {
  agent.destroy();
  try {
    if (containerId) docker('rm', '-f', containerId);
  } finally {
    const closed = new Promise(resolve => upstream.close(resolve));
    for (const socket of sockets) socket.destroy();
    await closed;
  }
}
