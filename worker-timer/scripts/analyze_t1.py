"""Summarize time-one-way run 1 (guest-t1.sh): the screen (per arm and load: latency, rate, CPUs
busy, CPU per request, each with Welch 95% against main), the real-app screen (heartbeat lateness,
timeouts) and the stock-harness A/B (best run per round as the arena reports it).
Usage: python analyze_t1.py <out dir>"""
import json, math, re, statistics as st, sys
from collections import defaultdict
from pathlib import Path

out = Path(sys.argv[1])
MS = {'us': 1e-3, 'ms': 1.0, 's': 1e3}
T95 = {1: 12.71, 2: 4.30, 3: 3.18, 4: 2.78, 5: 2.57, 6: 2.45, 7: 2.36, 8: 2.31, 9: 2.26, 10: 2.23}


def lat(text):
    m = re.search(r'^\s+Latency\s+([\d.]+)(us|ms|s)\s+([\d.]+)(us|ms|s)\s+([\d.]+)(us|ms|s)\s+([\d.]+)(us|ms|s)\s+([\d.]+)(us|ms|s)', text, re.M)
    r = re.search(r'^\s*(\d+) requests in ([\d.]+)s', text, re.M)
    if not m or not r:
        return None
    v = [float(m[i]) * MS[m[i + 1]] for i in (1, 3, 5, 7, 9)]
    return dict(mean=v[0], p50=v[1], p90=v[2], p99=v[3], p999=v[4], rps=int(r[1]) / float(r[2]))


def welch(a, b):
    """Percent change of mean(a) over mean(b) with a Welch 95% interval (delta method)."""
    if len(a) < 2 or len(b) < 2:
        return None
    ma, mb = st.mean(a), st.mean(b)
    va, vb = st.variance(a) / len(a), st.variance(b) / len(b)
    se = math.sqrt(va + vb)
    df = (va + vb) ** 2 / ((va ** 2 / (len(a) - 1) if va else 0) + (vb ** 2 / (len(b) - 1) if vb else 0) or 1e-12)
    t = T95.get(max(1, min(10, int(df))), 2.0)
    return 100 * (ma - mb) / mb, 100 * (ma - mb - t * se) / mb, 100 * (ma - mb + t * se) / mb


def hist(pairs, bin_us):
    n = sum(c for _, c in pairs)
    if not n:
        return None
    mean = sum((b + 0.5) * bin_us * c for b, c in pairs) / n
    def pct(p):
        k = p * n; acc = 0
        for b, c in sorted(pairs):
            acc += c
            if acc >= k:
                return (b + 0.5) * bin_us
    return dict(n=n, mean=mean, p50=pct(.5), p99=pct(.99), max=(max(b for b, _ in pairs) + 1) * bin_us)


def probe(path, series):
    try:
        d = json.loads(path.read_text())
    except (ValueError, FileNotFoundError):
        return None, None
    if not d.get('threads'):
        return None, d.get('workers')
    agg = defaultdict(int)
    for t in d['threads']:
        for b, c in t.get(series, []):
            agg[b] += c
    return hist(list(agg.items()), d['bin_ns'] / 1000), d.get('workers')


def point(d, n):
    g = d / f'{n}.gcannon'
    if not g.exists():
        return None
    L = lat(g.read_text(errors='replace'))
    if not L:
        return None
    cpuf = d / f'{n}.cpu'
    if cpuf.exists():
        t0, t1, c0, c1 = map(float, cpuf.read_text().split())
        L['cpus'] = (c1 - c0) / 1e6 / (t1 - t0)
        L['us_req'] = (c1 - c0) / (L['rps'] * (t1 - t0))
    _, w1 = probe(d / f'{n}.probe.json', 'park')
    _, w0 = probe(d / f'{n}.probe0.json', 'park')
    if w1 and w0 and 'cpus' in L:
        L['parks_s_worker'] = (sum(w['parks'] for w in w1) - sum(w['parks'] for w in w0)) / (t1 - t0) / len(w1)
    return L


def fmt(xs, k, f='{:.2f}'):
    v = [x[k] for x in xs if k in x]
    if not v:
        return '-'
    s = f.format(st.mean(v))
    return s + (f' ±{f.format((max(v) - min(v)) / 2)}' if len(v) > 1 else '')


def ci(xs, ys, k):
    w = welch([x[k] for x in xs if k in x], [y[k] for y in ys if k in y])
    return '-' if not w else f'{w[0]:+.1f}% ({w[1]:+.1f}..{w[2]:+.1f})'


# Screen.
rows = defaultdict(list)
for d in sorted((out / 'screen').glob('r[0-9]-*')):
    arm = d.name.split('-', 1)[1]
    for c in (1024, 4096, 16000):
        p = point(d, f'L-{c}')
        if p:
            rows[(arm, c)].append(p)
print('## Screen: /delay/10, 32 workers, 8 s per point, arms alternated (mean ± half range across rounds)\n')
print('| arm | conns | n | rps | mean ms | p99 ms | CPUs busy | CPU us/req | parks/s/worker | CPU us/req vs main | mean vs main |')
print('|---|---|---|---|---|---|---|---|---|---|---|')
for c in (1024, 4096, 16000):
    for arm in sorted({a for a, cc in rows if cc == c}, key=lambda a: (a != 'main', a)):
        rs = rows[(arm, c)]; base = rows.get(('main', c), [])
        print(f"| {arm} | {c} | {len(rs)} | {fmt(rs, 'rps', '{:,.0f}')} | {fmt(rs, 'mean', '{:.3f}')} | {fmt(rs, 'p99')} | {fmt(rs, 'cpus')} | {fmt(rs, 'us_req')} | {fmt(rs, 'parks_s_worker', '{:,.0f}')} | {ci(rs, base, 'us_req') if arm != 'main' else ''} | {ci(rs, base, 'mean') if arm != 'main' else ''} |")

# Real-app screen.
print('\n## Real-app screen (two rounds per arm)\n')
app = defaultdict(list)
for d in sorted((out / 'app').glob('r[0-9]-*')):
    arm = d.name.split('-', 1)[1]
    for n in ('delay-4096', 'timeout-4096', 'timeout-16000', 'timeout-ok-4096'):
        p = point(d, n)
        if p:
            p['hb'] = {s: probe(d / f'{n}.probe.json', s)[0] for s in ('hb1000', 'hb100', 'hb25')}
            app[(arm, n)].append(p)
    app[(arm, 'idle')].append({'hb': {s: probe(d / 'idle.probe.json', s)[0] for s in ('hb1000', 'hb100', 'hb25')}})
print('| arm | load | rps | mean ms | p99 ms | CPUs busy | CPU us/req | hb 1 s late mean/p99/max us | hb 100 ms | hb 25 ms |')
print('|---|---|---|---|---|---|---|---|---|---|')
def hbf(rs, s):
    hs = [r['hb'][s] for r in rs if r.get('hb', {}).get(s)]
    if not hs:
        return '-'
    return f"{st.mean(h['mean'] for h in hs):.0f}/{st.mean(h['p99'] for h in hs):.0f}/{max(h['max'] for h in hs):.0f}"
for n in ('idle', 'delay-4096', 'timeout-4096', 'timeout-16000', 'timeout-ok-4096'):
    for arm in sorted({a for a, nn in app if nn == n}):
        rs = app[(arm, n)]
        print(f"| {arm} | {n} | {fmt(rs, 'rps', '{:,.0f}')} | {fmt(rs, 'mean', '{:.3f}')} | {fmt(rs, 'p99')} | {fmt(rs, 'cpus')} | {fmt(rs, 'us_req')} | {hbf(rs, 'hb1000')} | {hbf(rs, 'hb100')} | {hbf(rs, 'hb25')} |")

# Stock harness.
print('\n## Stock harness (best of the harness runs per round, as the arena reports)\n')
hrows = defaultdict(list)
for d in sorted(out.glob('r[0-9]*-*-*')):
    if not (d / 'harness.log').exists():
        continue
    m = re.match(r'r(\d+)-(.+)-(async|baseline|limited-conn)$', d.name)
    if not m:
        continue
    text = (d / 'harness.log').read_text(errors='replace')
    best = re.search(r'=== Best: (\d+) req/s \(CPU: ([\d.]+)%', text)
    if not best:
        continue
    blocks = re.split(r'\n(?=.*Thread Stats)', text)
    runs = []
    for b in blocks:
        L = lat(b)
        cpu = re.search(r'\[info\] CPU ([\d.]+)%', b)
        if L and cpu:
            L['cpus'] = float(cpu[1]) / 100; runs.append(L)
    rps, cpu = int(best[1]), float(best[2]) / 100
    pick = min(runs, key=lambda r: abs(r['rps'] - rps)) if runs else {}
    spread = None
    sp = d / 'spread.jsonl'
    if sp.exists():
        busy = []
        for line in sp.read_text().splitlines():
            try:
                j = json.loads(line)
            except ValueError:
                continue
            if 'busy_pct' in j:
                v = list(j['busy_pct'].values())
                if sum(v) > 50 * len(v) / 4:
                    busy.append(st.pstdev(v))
        spread = st.mean(busy) if busy else None
    hrows[(m[2], m[3])].append(dict(rps=rps, cpus=cpu, us_req=cpu * 1e6 / rps, mean=pick.get('mean', float('nan')), p99=pick.get('p99', float('nan')), **({'spread': spread} if spread is not None else {})))
print('| arm | profile | n | best rps | mean ms | p99 ms | CPUs busy | CPU us/req | per-CPU busy stdev % | rps vs main2 | CPU us/req vs main2 |')
print('|---|---|---|---|---|---|---|---|---|---|---|')
for prof in ('async', 'baseline', 'limited-conn'):
    for arm in sorted({a for a, p in hrows if p == prof}, key=lambda a: (a != 'main2', a)):
        rs = hrows[(arm, prof)]; base = hrows.get(('main2', prof), [])
        print(f"| {arm} | {prof} | {len(rs)} | {fmt(rs, 'rps', '{:,.0f}')} | {fmt(rs, 'mean', '{:.2f}')} | {fmt(rs, 'p99')} | {fmt(rs, 'cpus')} | {fmt(rs, 'us_req')} | {fmt(rs, 'spread', '{:.1f}')} | {ci(rs, base, 'rps') if arm != 'main2' else ''} | {ci(rs, base, 'us_req') if arm != 'main2' else ''} |")
