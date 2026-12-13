import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { gunzipSync } from 'node:zlib';
import { resolve, join } from 'node:path';
import { selectedApps } from '../../../../workloads/registry.mjs';
import { verifyArtifact } from '../../../parity.mjs';

const directory = resolve(process.argv[2]);
const round = JSON.parse(await readFile(join(directory, 'coverage.json')));
assert.equal(round.group, 'recoverable-live');
assert.deepEqual(round.cells.map(c => c.app), selectedApps(round.group));
assert.equal(round.cells.find(c => c.app === 'laravel').parity, 'passed');
if (round.cells.some(c => c.parity !== 'passed' || c.measurement !== 'complete')) assert.equal(round.readyForLoad, false);
const read = async scenario => JSON.parse(gunzipSync(await readFile(join(directory, `laravel-${scenario}.json.gz`))));
const check = (artifact, scenario) => assert.deepEqual(artifact.summary,
  verifyArtifact(artifact, { app: 'laravel', group: round.group, scenario }));
const original = await read('normal');
const plan = JSON.parse(await readFile(join(directory, 'plan.json')));
assert.equal(plan.group, round.group);
for (const key of ['commit', 'diffSha256', 'contractSha256', 'code']) assert.deepEqual(original.provenance[key], plan[key]);
const mutations = [
  ['borrowed HTTP origin', a => { a.network.find(r => r.kind === 'native-livewire-response').url = 'http://wrong.example/livewire/update'; }],
  ['borrowed socket origin', a => { a.network.find(r => r.kind === 'native-websocket-created').url = 'ws://wrong.example/app/key'; }],
  ['missing original socket', a => { a.network = a.network.filter(r => r.kind !== 'native-websocket-created'); }],
  ['missing native request', a => { const id = a.network.find(r => r.kind === 'native-livewire-response').requestId; a.network = a.network.filter(r => r.kind !== 'request' || r.requestId !== id); }],
  ['changed Reverb event', a => { const frame = a.network.find(r => r.kind === 'native-websocket-received' && r.response.payloadData.includes('delivery')); const body = JSON.parse(frame.response.payloadData); const data = JSON.parse(body.data); data.packet.event.effectId = 'forged'; body.data = JSON.stringify(data); frame.response.payloadData = JSON.stringify(body); }],
  ['changed native effect count', a => { a.network.find(r => r.kind === 'native-livewire-response' && r.body.components.some(c => c.effects.dispatches?.some(d => d.params?.packet?.kind === 'event'))).body.components[0].effects.dispatches.find(d => d.params.packet.kind === 'event').params.packet.nativeCount++; }],
  ['changed DOM row', a => { a.capture.records.find(r => r.kind === 'event').state[0].priceCents++; }],
  ['changed native resources', a => { a.capture.records.find(r => r.kind === 'resources').inventory.nativeSocketBufferBytes = 0; }],
  ['borrowed inspected container', a => { const instance = JSON.parse(a.provenance.instance.stdout); instance.Image = 'sha256:' + '0'.repeat(64); a.provenance.instance.stdout = JSON.stringify(instance); }],
];
for (const [name, mutate] of mutations) {
  const copy = structuredClone(original); mutate(copy); assert.throws(() => check(copy, 'normal'), name);
  console.log('Laravel shared real-capture mutation rejected: ' + name);
}
for (const scenario of ['normal', 'disconnect', 'missed-updates', 'expired-cursor', 'gap', 'slow-reader']) {
  const artifact = await read(scenario); check(artifact, scenario);
  assert.deepEqual(artifact.provenance, original.provenance);
  const text = JSON.stringify(artifact);
  assert.doesNotMatch(text, /"(?:checksum|_token|csrf|set-cookie)"\s*:/i, 'reusable credentials retained');
  assert.doesNotMatch(artifact.html, /wire:snapshot=|name="csrf-token"|livewireScriptConfig/i);
  console.log(JSON.stringify({ scenario, profile: artifact.profile, image: artifact.provenance.imageId, sourceCommit: artifact.provenance.commit, summary: artifact.summary }));
}
