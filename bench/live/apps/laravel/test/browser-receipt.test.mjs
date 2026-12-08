import assert from 'node:assert/strict';
import { mkdir, mkdtemp, readFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, sep } from 'node:path';
import test from 'node:test';
import { pathToFileURL } from 'node:url';
import { writeBrowserReceipt } from './browser-receipt.mjs';

async function destination(t) {
  const root = await mkdtemp(join(tmpdir(), 'laravel-browser-receipt-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const directory = pathToFileURL(join(root, 'receipts') + sep);
  return { directory, file: new URL('browser-raw.jsonl', directory) };
}

test('bounded browser receipt creates its directory and keeps the JSONL overwrite format', async (t) => {
  const { directory, file } = await destination(t);
  const scenario = 'normal', settings = { group: 'recoverable-live' };
  const capture = { schema: 'test-schema', contract: 'test-contract', records: [{ kind: 'state' }] };
  const network = [{ kind: 'write-response', status: 200 }];
  await writeBrowserReceipt([{ scenario, settings, capture, network }], directory);
  const header = { kind: 'case', scenario, settings, schema: capture.schema, contract: capture.contract };
  const expected = [header, { kind: 'application-record', scenario, record: capture.records[0] },
    { kind: 'native-network-record', scenario, record: network[0] }].map(record => JSON.stringify(record)).join('\n') + '\n';
  assert.equal(await readFile(file, 'utf8'), expected);

  await writeBrowserReceipt([{ scenario, settings, capture: { ...capture, records: [] }, network: [] }], directory);
  assert.equal(await readFile(file, 'utf8'), JSON.stringify(header) + '\n');
});

test('bounded browser receipt surfaces a real write error', async (t) => {
  const { directory, file } = await destination(t);
  await mkdir(directory);
  await mkdir(file);
  await assert.rejects(writeBrowserReceipt([], directory), { code: 'EISDIR' });
});
