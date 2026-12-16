"""Summarize time-one-way run 5 (guest-t5.sh): the screen (per arm and load: latency, rate, CPUs
busy, CPU per request and worker wakes, each with Welch 95% against base), system calls counted
apart in round 1, idle and low-load wakes, and the stock-harness A/B.
Usage: python analyze_t5.py <out dir>"""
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
    w = wakes(d / f'{n}.sched0', d / f'{n}.sched1')
    if w is not None and 'cpus' in L:
        L['parks_s_worker'] = w / (t1 - t0)
    return L


def sched(path):
    rows = {}
    for line in path.read_text().splitlines():
        f = line.split()
        if len(f) >= 7 and f[1].startswith('corten-core'):
            rows[f[0]] = int(f[5])
    return rows


def wakes(p0, p1):
    """Voluntary context switches a worker thread, between two samples: each is a block in epoll."""
    if not (p0.exists() and p1.exists()):
        return None
    a, b = sched(p0), sched(p1)
    common = [t for t in b if t in a]
    if not common:
        return None
    return sum(b[t] - a[t] for t in common) / len(common)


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
perround = []
rows = defaultdict(list)
for d in sorted((out / 'screen').glob('r[0-9]-*')):
    arm = d.name.split('-', 1)[1]
    for c in (1024, 4096, 16000):
        p = point(d, f'L-{c}')
        if p:
            rows[(arm, c)].append(p)
            perround.append(('screen', d.name.split('-', 1)[0], arm, c, p))
print('## Screen: /delay/10, 32 workers, 8 s per point, arms alternated (mean ± half range across rounds)\n')
print('| arm | conns | n | rps | mean ms | p99 ms | CPUs busy | CPU us/req | wakes/s/worker | CPU us/req vs base | mean vs base | p99 vs base |')
print('|---|---|---|---|---|---|---|---|---|---|---|---|')
for c in (1024, 4096, 16000):
    for arm in sorted({a for a, cc in rows if cc == c}, key=lambda a: (a != 'base', a)):
        rs = rows[(arm, c)]; base = rows.get(('base', c), [])
        print(f"| {arm} | {c} | {len(rs)} | {fmt(rs, 'rps', '{:,.0f}')} | {fmt(rs, 'mean', '{:.3f}')} | {fmt(rs, 'p99')} | {fmt(rs, 'cpus')} | {fmt(rs, 'us_req')} | {fmt(rs, 'parks_s_worker', '{:,.0f}')} | {ci(rs, base, 'us_req') if arm != 'base' else ''} | {ci(rs, base, 'mean') if arm != 'base' else ''} | {ci(rs, base, 'p99') if arm != 'base' else ''} |")

# System calls and switches, counted apart from the measured runs in round 1.
print('\n## Round 1, counted apart (perf stat on the server CPUs, 8 s under load): a request\n')
print('| arm | conns | rps | syscalls | timerfd_settime | epoll waits | switches |')
print('|---|---|---|---|---|---|---|')
for d in sorted((out / 'screen').glob('r1-*')):
    arm = d.name.split('-', 1)[1]
    for c in (4096, 16000):
        pf, gf = d / f'P-{c}.perfstat', d / f'P-{c}.gcannon'
        if not (pf.exists() and gf.exists()):
            continue
        L = lat(gf.read_text(errors='replace'))
        if not L:
            continue
        ev = {}
        for line in pf.read_text().splitlines():
            f = line.split(',')
            if len(f) > 2 and f[0].replace('.', '').isdigit():
                ev[f[2]] = float(f[0])
        reqs = L['rps'] * 8
        g = lambda *ks: sum(ev.get(k, 0) for k in ks) / reqs if any(k in ev for k in ks) else float('nan')
        print(f"| {arm} | {c} | {L['rps']:,.0f} | {g('raw_syscalls:sys_enter'):.2f} | {g('syscalls:sys_enter_timerfd_settime'):.3f} | {g('syscalls:sys_enter_epoll_wait', 'syscalls:sys_enter_epoll_pwait', 'syscalls:sys_enter_epoll_pwait2'):.3f} | {g('context-switches'):.3f} |")
for p in sorted((out / 'screen').glob('r1-*/perf-16000.txt')):
    print(f'\nprofile: {p.relative_to(out)}')

# Wakes: after a burst, 60 s idle, then 60 s at 64 connections.
print('\n## Wakes: 60 s idle after a burst at 16,000, then 60 s at 64 connections (two rounds)\n')
print('| arm | idle wakes/s/worker | idle CPU ms/s | low-load wakes/s/worker | low-load rps | low-load mean ms | low-load CPU us/req |')
print('|---|---|---|---|---|---|---|')
wk = defaultdict(list)
for d in sorted((out / 'wakes').glob('r[0-9]-*')):
    arm = d.name.split('-', 1)[1]
    r = {}
    for ph in ('idle', 'low'):
        cf = d / f'{ph}.cpu'
        if not cf.exists():
            continue
        t0, t1, c0, c1 = map(float, cf.read_text().split())
        w = wakes(d / f'{ph}.sched0', d / f'{ph}.sched1')
        if w is not None:
            r[f'{ph}_wakes'] = w / (t1 - t0)
        r[f'{ph}_cpu_ms'] = (c1 - c0) / 1e3 / (t1 - t0)
        if ph == 'low' and (d / 'low.gcannon').exists():
            L = lat((d / 'low.gcannon').read_text(errors='replace'))
            if L:
                r['low_rps'], r['low_mean'] = L['rps'], L['mean']
                r['low_us_req'] = (c1 - c0) / (L['rps'] * (t1 - t0))
    wk[arm].append(r)
for arm in sorted(wk, key=lambda a: (a != 'base', a)):
    rs = wk[arm]
    print(f"| {arm} | {fmt(rs, 'idle_wakes', '{:,.1f}')} | {fmt(rs, 'idle_cpu_ms', '{:.2f}')} | {fmt(rs, 'low_wakes', '{:,.0f}')} | {fmt(rs, 'low_rps', '{:,.0f}')} | {fmt(rs, 'low_mean', '{:.3f}')} | {fmt(rs, 'low_us_req')} |")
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
    perround.append(('harness', 'r' + m[1], m[2], m[3], dict(rps=rps, cpus=cpu, us_req=cpu * 1e6 / rps, mean=pick.get('mean', float('nan')), p99=pick.get('p99', float('nan')))))
    hrows[(m[2], m[3])].append(dict(rps=rps, cpus=cpu, us_req=cpu * 1e6 / rps, mean=pick.get('mean', float('nan')), p99=pick.get('p99', float('nan')), **({'spread': spread} if spread is not None else {})))
print('| arm | profile | n | best rps | mean ms | p99 ms | CPUs busy | CPU us/req | per-CPU busy stdev % | rps vs base | CPU us/req vs base |')
print('|---|---|---|---|---|---|---|---|---|---|---|')
for prof in ('async', 'baseline', 'limited-conn'):
    for arm in sorted({a for a, p in hrows if p == prof}, key=lambda a: (a != 'base6', a)):
        rs = hrows[(arm, prof)]; base = hrows.get(('base6', prof), [])
        print(f"| {arm} | {prof} | {len(rs)} | {fmt(rs, 'rps', '{:,.0f}')} | {fmt(rs, 'mean', '{:.2f}')} | {fmt(rs, 'p99')} | {fmt(rs, 'cpus')} | {fmt(rs, 'us_req')} | {fmt(rs, 'spread', '{:.1f}')} | {ci(rs, base, 'rps') if arm != 'base6' else ''} | {ci(rs, base, 'us_req') if arm != 'base6' else ''} |")

print('\n## Each round (screen: one 8 s run a point; harness: the best run of the round)\n')
print('| part | round | arm | load | rps | mean ms | p99 ms | CPUs busy | CPU us/req | wakes/s/worker |')
print('|---|---|---|---|---|---|---|---|---|---|')
for part, r, arm, load, p in perround:
    print(f"| {part} | {r} | {arm} | {load} | {p.get('rps', float('nan')):,.0f} | {p.get('mean', float('nan')):.3f} | {p.get('p99', float('nan')):.2f} | {p.get('cpus', float('nan')):.2f} | {p.get('us_req', float('nan')):.2f} | {p.get('parks_s_worker', float('nan')):,.0f} |")
