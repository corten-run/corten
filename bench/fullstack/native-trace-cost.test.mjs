import assert from 'node:assert/strict';
import { once } from 'node:events';
import { execFileSync } from 'node:child_process';
import { Agent, createServer, request } from 'node:http';
import { test } from 'node:test';
import { cleanupResources, createOwnedContainer } from './native-trace-cost.mjs';

test('cleanup aggregates every removal and local-resource error', async () => {
  const active = new Set(['before', 'after']), attempted = [];
  const remove = name => { attempted.push(name); throw new Error(name); };
  const agents = [{ destroy() { attempted.push('agent'); throw new Error('agent'); } }];
  const upstream = {
    closeAllConnections() { attempted.push('connections'); throw new Error('connections'); },
    close(done) { attempted.push('server'); done(new Error('server')); },
  };
  await assert.rejects(cleanupResources(active, remove, agents, upstream), error => {
    assert.ok(error instanceof AggregateError);
    assert.deepEqual(error.errors.map(error => error.message), ['before', 'after', 'agent', 'connections', 'server']);
    assert.equal(error.cause, undefined);
    return true;
  });
  assert.deepEqual(attempted, ['before', 'after', 'agent', 'connections', 'server']);
  assert.deepEqual([...active], ['before', 'after']);
});

test('successful cleanup leaves the original failure unchanged', async () => {
  const original = new Error('operation failed'), active = new Set(['before', 'after']), removed = [];
  const upstream = { closeAllConnections() {}, close(done) { done(); } };
  await assert.rejects(async () => {
    try { throw original; }
    finally { await cleanupResources(active, name => removed.push(name), [], upstream, original); }
  }, error => error === original);
  assert.deepEqual(removed, ['before', 'after']);
  assert.equal(active.size, 0);
});

test('native Docker cleanup controls remove both containers and close live HTTP resources',
  { skip: process.env.NATIVE_TRACE_COST_CLEANUP !== '1', timeout: 120_000 }, async () => {
    const docker = (...args) => execFileSync('docker', args, { encoding: 'utf8', timeout: 30_000 }).trim();
    docker('image', 'inspect', 'alpine:3'); // Local image only; never pull a test prerequisite.
    for (const failFirst of [false, true]) {
      const names = ['before', 'after'].map(version => `native-cost-cleanup-${process.pid}-${Number(failFirst)}-${version}`);
      const active = new Set(), server = createServer((req, res) => res.end('ready'));
      const agent = new Agent({ keepAlive: true });
      const removed = [], ids = [], original = new Error('native control operation failed');
      try {
        await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
        await new Promise((resolve, reject) => {
          const req = request(`http://127.0.0.1:${server.address().port}`, { agent }, res => {
            res.resume(); res.on('error', reject); res.on('end', resolve);
          }); req.on('error', reject); req.end();
        });
        const sockets = Object.values(agent.freeSockets).flat();
        assert.equal(sockets.length, 1, 'control must retain a real keep-alive socket');
        const closed = Promise.all(sockets.map(socket => once(socket, 'close')));
        for (const name of names) {
          const id = createOwnedContainer(docker, active, name, ['--pull=never', '--network', 'none',
            '--label', 'agent.owner=codex', '--label', 'agent.task=native-trace-cost-cleanup-test', 'alpine:3', 'sleep', '120']);
          ids.push(id); docker('start', id);
        }
        const cleanup = cleanupResources(active, name => {
          removed.push(name);
          if (failFirst && name === ids[0]) throw new Error('injected first removal failure');
          docker('rm', '-f', '-v', name);
        }, [agent], server, original);
        if (failFirst) await assert.rejects(cleanup, error => {
          assert.equal(error.cause, original);
          assert.deepEqual(error.errors.map(error => error.message), [original.message, 'injected first removal failure']);
          return true;
        });
        else await cleanup;
        await closed;
        assert.deepEqual(removed, ids);
        assert.equal(server.listening, false);
        assert.equal(Object.values(agent.freeSockets).flat().length, 0);
        assert.deepEqual([...active], failFirst ? [ids[0]] : []);
        const remaining = docker('ps', '-a', '--no-trunc', '--format', '{{.ID}}').split(/\r?\n/).filter(id => ids.includes(id));
        assert.deepEqual(remaining, failFirst ? [ids[0]] : []);
      } finally {
        const errors = [];
        for (const name of active) try { docker('rm', '-f', '-v', name); } catch (error) { errors.push(error); }
        agent.destroy(); server.closeAllConnections();
        if (server.listening) await new Promise(resolve => server.close(resolve));
        if (errors.length) throw new AggregateError(errors, 'Native cleanup control teardown failed');
      }
    }
  });
