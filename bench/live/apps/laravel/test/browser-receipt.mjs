import { mkdir, writeFile } from 'node:fs/promises';

export async function writeBrowserReceipt(receipts, directory = new URL('./receipts/', import.meta.url)) {
  const bytes = receipts.flatMap(({ scenario, settings, capture, network }) => [
    JSON.stringify({ kind: 'case', scenario, settings, schema: capture.schema, contract: capture.contract }),
    ...capture.records.map(record => JSON.stringify({ kind: 'application-record', scenario, record })),
    ...network.map(record => JSON.stringify({ kind: 'native-network-record', scenario, record })),
  ]).join('\n') + '\n';
  await mkdir(directory, { recursive: true });
  await writeFile(new URL('browser-raw.jsonl', directory), bytes);
}
