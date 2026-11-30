import assert from 'node:assert/strict';
import { spawn, execFileSync } from 'node:child_process';
import { once } from 'node:events';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

// Trace response writes from the actual unpadded API binaries, not a separate
// build or a handler that sends a special marker. No perf/load is involved.
const [planPath, repo, bins, dest] = process.argv.slice(2);
const { readBatch } = await import(pathToFileURL(resolve(repo, 'bench/placement/request.mjs')));
const { unexpected } = await import(pathToFileURL(resolve(repo, 'bench/request-cost/requests.mjs')));
const plan = JSON.parse(readFileSync(planPath));
const port = 18083;
mkdirSync(dest);

async function capture(side, w) {
  const prefix = resolve(dest, `${side}-${w.name}`);
  const child = spawn('timeout', ['-k', '3', '20', 'strace', '-k', '-s', '4096', '-e', 'trace=write,writev,sendto,sendmsg', '-o', `${prefix}.trace`,
    'taskset', '-c', String(plan.host.cpus.server), 'sh', '-c', `exec ${plan.probe.start}`], {
    env: { PATH: process.env.PATH, HOME: process.env.HOME, BIN: resolve(bins, side), PORT: String(port) },
    stdio: ['ignore', 'ignore', 'pipe'],
  });
  const closed = once(child, 'close');
  let stderr = '';
  let reply;
  try {
    await new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error(`READY timeout: ${stderr}`)), 10_000);
      child.stderr.on('data', chunk => {
        stderr += chunk.toString();
        if (/^READY api on 18083 own_http1=on$/m.test(stderr)) {
          clearTimeout(timer);
          resolve();
        }
      });
      closed.then(([code, signal]) => {
        clearTimeout(timer);
        reject(new Error(`traced server stopped before READY: ${code ?? signal}: ${stderr}`));
      }, reject);
    });
    assert.match(stderr, /^ALLOCATOR jemalloc$/m);
    const [r] = await readBatch(port, w.request, 5_000);
    assert.equal(unexpected(`${w.name}-own`, Buffer.concat([r.raw, r.body])), null);
    writeFileSync(`${prefix}.headers`, r.raw);
    writeFileSync(`${prefix}.body`, r.body);
    reply = r;
  } finally {
    child.kill('SIGTERM');
    await closed;
    writeFileSync(`${prefix}.stderr`, stderr);
  }
  const trace = readFileSync(`${prefix}.trace`, 'utf8').split('\n');
  const writes = trace.map((line, i) => /^\w+\(.*"HTTP\/1\.1 200 /.test(line) ? i : -1).filter(i => i >= 0);
  assert.equal(writes.length, 1, `${side} ${w.name}: expected one socket write containing the 200 status`);
  const start = writes[0];
  assert.match(trace[start], /\)\s+= [1-9]\d*$/);
  let end = start + 1;
  while (trace[end]?.startsWith(' > ')) end++;
  const binary = resolve(bins, side);
  // strace reports file offsets, and libunwind need not name local Rust symbols.
  // Translate file offsets through the executable ELF LOAD segment before
  // resolving call sites (return PC minus one) in the unmodified binary.
  const loads = execFileSync('readelf', ['-lW', binary], { encoding: 'utf8' }).split('\n')
    .filter(line => /^\s*LOAD\s/.test(line)).map(line => line.trim().split(/\s+/))
    .filter(fields => fields.slice(5, -1).includes('E'))
    .map(fields => [fields[1], fields[2], fields[4]].map(Number));
  const sites = trace.slice(start + 1, end).filter(line => line.startsWith(` > ${binary}(`)).map(line => {
    const pc = Number(/\[(0x[0-9a-f]+)\]$/.exec(line)?.[1]) - 1;
    const segment = loads.find(([offset, , size]) => offset <= pc && pc < offset + size);
    assert.ok(segment, `no executable segment for ${line}`);
    return `0x${(pc - segment[0] + segment[1]).toString(16)}`;
  });
  assert.ok(sites.length, 'the response syscall has no traced stack frame in the probe');
  const stack = execFileSync('addr2line', ['-f', '-C', '-e', binary, ...sites], { encoding: 'utf8' });
  writeFileSync(`${prefix}.stack`, `${trace[start]}\n${stack}`);
  const callees = stack.split('\n').filter((_, i) => i % 2 === 0);
  const hyper = callees.find(line => /^<hyper::proto::h1::/.test(line));
  const corten = callees.find(line => /^(?:corten::h1::(?:serving|serve)\b|<corten::h1::Conn<[^\n]*?::(?:poll_flush|flush|deliver|close|poll_body)\b)/.test(line));
  const isHyper = side === 'base' && w.name === 'post';
  assert.ok(isHyper ? hyper?.includes('corten::h1::handoff::Rewound') : corten && !hyper,
    `${side} ${w.name}: wrong or missing socket-writer stack\n${stack}`);
  const writer = isHyper ? 'hyper Buffered::poll_flush on Corten handoff (Rewound)' : corten;
  console.log(`${side} ${w.name}: own_http1=on; ${reply.line}, body ${reply.body}; ${trace[start].split('(')[0]} via ${writer}`);
  return reply;
}

const withoutDate = r => r.raw.toString('latin1').split('\r\n').filter(line => !/^date:/i.test(line));
for (const w of plan.workloads.filter(w => ['post', 'get'].includes(w.name))) {
  const base = await capture('base', w);
  const head = await capture('head', w);
  assert.deepEqual(withoutDate(base), withoutDate(head), `${w.name}: raw response headers differ after Date`);
  assert.deepEqual(base.body, head.body, `${w.name}: response bodies differ`);
  console.log(`${w.name}: exact status, ordered header lines apart from Date, and body bytes match`);
}
