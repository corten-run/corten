import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';

export function createOwnedContainer(docker, active, name, args) {
  const token = randomUUID();
  try {
    const id = docker('create', '--name', name, '--label', 'agent.run=' + token, ...args);
    assert.match(id, /^[0-9a-f]{64}$/, 'docker create must return an immutable container ID');
    active.add(id);
    return id;
  } catch (original) {
    // A daemon may create the container before the client reports a failure.
    // A name alone (even with our usual task labels) never proves ownership.
    let container;
    try { container = JSON.parse(docker('inspect', '--format', '{{json .}}', name)); } catch {}
    if (container?.Name === '/' + name && container.Config?.Labels?.['agent.run'] === token && /^[0-9a-f]{64}$/.test(container.Id)) {
      active.add(container.Id);
    }
    throw original;
  }
}

export async function cleanupResources(active, remove, agents, upstream, original, finalizers = []) {
  const errors = [];
  const attempt = async work => { try { await work(); } catch (error) { errors.push(error); } };
  for (const name of active) await attempt(async () => { await remove(name); active.delete(name); });
  for (const agent of agents) await attempt(() => agent.destroy());
  await attempt(() => upstream.closeAllConnections());
  await attempt(() => new Promise((resolve, reject) => upstream.close(error => error ? reject(error) : resolve())));
  for (const finalize of finalizers) await attempt(finalize);
  if (errors.length) throw new AggregateError(original === undefined ? errors : [original, ...errors],
    'Native trace cost cleanup failed', { cause: original });
}
