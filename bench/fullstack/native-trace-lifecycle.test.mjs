import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { test } from 'node:test';
import { cleanupResources, createOwnedContainer } from './native-trace-cost.mjs';

for (const real of [false, true]) for (const mode of ['collision', 'partial', 'start']) {
  test((real ? 'native' : 'simulated') + ' trace container ownership on ' + mode,
    { skip: real && process.env.NATIVE_TRACE_COST_CLEANUP !== '1', timeout: 120_000 }, async () => {
      const name = 'trace-ownership-' + process.pid + '-' + mode;
      const active = new Set(), removed = [];
      const args = ['--pull=never', '--network', 'none', '--label', 'agent.owner=codex',
        '--label', 'agent.task=native-trace-lifecycle-test', '-v', '/owned-test-volume', 'alpine:3', 'sleep', '120'];
      const docker = (...argv) => execFileSync('docker', argv, { encoding: 'utf8', timeout: 30_000 }).trim();
      let id, volume, label;
      try {
        if (real && mode === 'collision') id = docker('create', '--name', name, '--label', 'agent.run=foreign', ...args);
        const original = new Error(mode);
        const create = (...argv) => {
          if (argv[0] === 'inspect') {
            assert.equal(argv.at(-1), name);
            return real ? docker(...argv) : JSON.stringify({ Id: id, Name: '/' + name, Config: { Labels: { 'agent.run': label } } });
          }
          assert.equal(argv[0], 'create');
          label = mode === 'collision' ? 'foreign' : argv.find(arg => arg.startsWith('agent.run=')).slice(10);
          if (!id) id = real ? docker(...argv) : '1'.repeat(64);
          if (real) volume = docker('inspect', '--format', '{{(index .Mounts 0).Name}}', id);
          if (mode !== 'start') throw original;
          return id;
        };
        assert.throws(() => {
          assert.equal(createOwnedContainer(create, active, name, args), id);
          throw original; // Start failed after an acknowledged create.
        }, error => error === original);
        await cleanupResources(active, key => {
          assert.equal(key, id);
          if (real) docker('rm', '-f', '-v', key);
          removed.push(key);
        }, [], { closeAllConnections() {}, close(done) { done(); } }, original);
        assert.deepEqual(removed, mode === 'collision' ? [] : [id]);
        if (real && mode === 'collision') assert.equal(docker('inspect', '--format', '{{.Id}}', id), id);
        else if (real) assert.throws(() => docker('volume', 'inspect', volume));
      } finally {
        if (real && id && !removed.includes(id)) docker('rm', '-f', '-v', id);
      }
    });
}
