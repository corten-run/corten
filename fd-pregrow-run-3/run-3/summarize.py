"""Summarize the fd-pregrow receipts. Usage: python summarize.py <out dir>.
Prints per-cell medians [min-max] over rounds and paired ratios (geometric mean of per-round ratios,
95% t interval), all measured; writes summary.json beside the receipts' parent."""
import json, math, os, re, statistics as st, sys
from pathlib import Path

O = Path(sys.argv[1])
T95 = {1: 12.71, 2: 4.30, 3: 3.18, 4: 2.78, 5: 2.57, 6: 2.45, 7: 2.36, 8: 2.31, 9: 2.26, 10: 2.23, 11: 2.20, 12: 2.18, 13: 2.16, 14: 2.14}
ARMS = tuple(os.environ.get('ARMS', 'a b c d').split())
PAIRS = [tuple(p.split('/')) for p in os.environ.get('PAIRS', 'b/a c/a d/a b/d c/b c/d').split()]


def q(x, k):
    x = sorted(x); return x[max(0, math.ceil(k * len(x)) - 1)]


def tcpext(p):
    l = p.read_text().splitlines(); i = next(i for i, x in enumerate(l) if x.startswith('TcpExt:'))
    return dict(zip(l[i].split()[1:], map(int, l[i + 1].split()[1:])))


def depth(p, port):
    try:
        for l in p.read_text().splitlines():
            f = l.split()
            if len(f) >= 4 and f[0] == 'LISTEN' and f[3].endswith(f':{port}'):
                return int(f[2])
    except OSError:
        pass


def usage(p):
    try:
        return next(int(l.split()[1]) for l in p.read_text().splitlines() if l.startswith('usage_usec'))
    except (OSError, StopIteration):
        return None


def idle(prefix):
    try: k = {l.split()[0]: int(l.split()[1]) for l in Path(prefix + '.memstat').read_text().splitlines()}
    except (OSError, ValueError, IndexError): k = {}
    try: cur = int(Path(prefix + '.current').read_text().split()[0]) / 2**20
    except (OSError, ValueError, IndexError): cur = None
    return dict(idle_kernel_kib=k['kernel'] / 1024 if 'kernel' in k else None, idle_mib=cur)


def agg(v):
    v = [x for x in v if x is not None]; return (st.median(v), min(v), max(v)) if v else None


def paired(rows, key, sel, a, b):
    per = []
    for r in sorted({x['round'] for x in rows}):
        x = [z[key] for z in rows if z['round'] == r and sel(z) and z['arm'] == a]
        y = [z[key] for z in rows if z['round'] == r and sel(z) and z['arm'] == b]
        if x and y and x[0] and y[0]: per.append(math.log(x[0] / y[0]))
    if len(per) < 2: return None
    mean = st.fmean(per); half = T95.get(len(per) - 1, 2.0) * st.stdev(per) / math.sqrt(len(per))
    return dict(ratio=math.exp(mean), lo=math.exp(mean - half), hi=math.exp(mean + half), n=len(per))


def show(pr):
    return f"{pr['ratio']:.3f} [{pr['lo']:.3f}-{pr['hi']:.3f}] n={pr['n']}" if pr else '-'


out = dict(bad=[])
# ── A: bursts ──
rows = []
for d in sorted((O / 'trials').iterdir()):
    r, arm, mode, n = d.name.split('-'); r = int(r[1:]); n = int(n)
    if not (d / 'ok').exists():
        out['bad'].append(d.name); continue
    b = json.loads((d / 'burst.json').read_text()); t0 = b['release']
    arr = [z for p in b['dial_timings'] for z in p[2]]; err = [e for p in b['dial_timings'] for e in p[3]]
    assert len(b['dial_timings']) == b['procs'] and len(arr) + len(err) == n and len({z[1] for z in arr}) == len(arr), (d, err[:2])
    assert {z[2] for z in arr} == {'TLSv1.3'}
    threads = (d / 'threads.txt').read_text(); assert ('corten-core-' in threads) == (mode == 'per'), d
    a, z = tcpext(d / 'net-before'), tcpext(d / 'net-after')
    tcp = [(x[4] - x[3]) * 1000 for x in arr]; ready = [(x[0] - t0) * 1000 for x in arr]
    end = max(t0 + 1, max(x[0] for x in arr))
    w1 = [ms for t, ms in b['latency'] if t0 <= t < t0 + 1]; wf = [ms for t, ms in b['latency'] if t0 <= t < end]
    assert len(w1) > 100 and max(t for t, _ in b['latency']) > end, d
    peak = (d / 'memory.peak').read_text().split() if (d / 'memory.peak').exists() else []
    c0, c1 = usage(d / 'cpu0'), usage(d / 'cpu1')
    fd = [int((d / f).read_text().split()[0]) if (d / f).exists() and (d / f).read_text().split() else None for f in ('fdsize.txt', 'fdsize-after.txt')]
    rows.append(dict(round=r, arm=arm, mode=mode, burst=n, depth=depth(d / 'listen.txt', 8081), errors=len(err), fd0=fd[0], fd1=fd[1],
                     over=z['ListenOverflows'] - a['ListenOverflows'], drop=z['ListenDrops'] - a['ListenDrops'],
                     synretrans=z['TCPSynRetrans'] - a['TCPSynRetrans'], slow=sum(t >= 900 for t in tcp),
                     tcp99=q(tcp, .99), ready50=q(ready, .5), readymean=st.fmean(ready), ready99=q(ready, .99), readymax=max(ready),
                     est50_1s=q(w1, .5), est99_1s=q(w1, .99), est999_1s=q(w1, .999), estmax_1s=max(w1), est99=q(wf, .99),
                     estmean_1s=st.fmean(w1), rps_1s=len(w1), rps_full=len(wf) / (end - t0),
                     lag99=q(b['observer_lag'], .99), peak_mib=int(peak[0]) / 2**20 if peak else None,
                     cpu_s=(c1 - c0) / 1e6 if c0 is not None and c1 is not None else None, **idle(str(d / 'idle'))))
print('A: burst trials', len(rows), 'not finished', out['bad'])
KEYS = ['depth', 'errors', 'over', 'drop', 'synretrans', 'slow', 'tcp99', 'ready50', 'readymean', 'ready99', 'readymax', 'est50_1s', 'estmean_1s',
        'est99_1s', 'est999_1s', 'estmax_1s', 'est99', 'rps_1s', 'rps_full', 'lag99', 'peak_mib', 'cpu_s', 'idle_kernel_kib', 'idle_mib']
table, ratios = {}, {}
for mode in ('default', 'per'):
    for n in (1024, 2048, 4096):
        for arm in ARMS:
            g = [x for x in rows if x['mode'] == mode and x['burst'] == n and x['arm'] == arm]
            if not g: continue
            s = {k: agg([x[k] for x in g]) for k in KEYS}; table[f'{mode} {n} {arm}'] = dict(n=len(g), **s)
            f = lambda k, p=1: f"{s[k][0]:.{p}f} [{s[k][1]:.{p}f}-{s[k][2]:.{p}f}]" if s[k] else '-'
            print(f"{mode:7} {n:5} {arm} n={len(g):2} depth {s['depth'][0]:.0f} err {f('errors',0)} over {f('over',0)} synretr {f('synretrans',0)} | "
                  f"est p50 {f('est50_1s',2)} mean {f('estmean_1s',2)} p99 {f('est99_1s')} p99.9 {f('est999_1s')} max {f('estmax_1s')} p99/full {f('est99')} "
                  f"req/1s {f('rps_1s',0)} | fd table {g[0]['fd0']}->{g[0]['fd1']} | ready mean {f('readymean')} p50 {f('ready50')} max {f('readymax')} | peak {f('peak_mib')} idle {f('idle_mib',2)} idle kernel KiB {f('idle_kernel_kib',0)} cpu-s {f('cpu_s',2)} lag99 {f('lag99',2)}")
        sel = lambda x, m=mode, k=n: x['mode'] == m and x['burst'] == k
        for a, b in PAIRS:
            line = []
            for key in ('est99_1s', 'est999_1s', 'est99', 'estmean_1s', 'rps_1s', 'readymean', 'ready50', 'readymax', 'peak_mib', 'idle_mib', 'idle_kernel_kib', 'cpu_s'):
                pr = paired(rows, key, sel, a, b)
                if pr: ratios[f'{mode} {n} {a}/{b} {key}'] = pr; line.append(f"{key} {show(pr)}")
            print(f"  {a}/{b} {mode} {n}: " + '; '.join(line))
out.update(burst_rows=rows, burst_table=table, burst_ratios=ratios)

# ── B: plain HTTP ──
def ms(v):
    m = re.match(r'([\d.]+)(us|ms|s)$', v)
    return float(m[1]) * {'us': 0.001, 'ms': 1.0, 's': 1000.0}[m[2]] if m else None


def kv(path):
    try:
        return {w[0]: int(w[1]) for l in path.read_text().splitlines() if len(w := l.split()) in (2, 3) and w[1].lstrip('-').isdigit()}
    except (OSError, ValueError):
        return {}


def split(base, ok):
    try:
        a, b = kv(Path(base + '.cpu0')), kv(Path(base + '.cpu1'))
        return dict(user_us=(b['user_usec'] - a['user_usec']) / ok, sys_us=(b['system_usec'] - a['system_usec']) / ok)
    except (KeyError, ZeroDivisionError):
        return dict(user_us=None, sys_us=None)


runs = []
for gc in sorted((O / 'runs').glob('*.gc')):
    m = re.match(r'r(\d+)-(\w)-(default|per)-(baseline|async|stagger)-x(\d+)$', gc.stem)
    if not m: continue
    base = str(O / 'runs' / gc.stem); t = gc.read_text(errors='replace')
    g = lambda pat: int(x[1]) if (x := re.search(pat, t)) else 0
    dur = re.search(r'requests in ([\d.]+)s', t); lat = re.search(r'^\s+Latency\s+(\S+)\s+(\S+)\s+(\S+)\s+(\S+)\s+(\S+)', t, re.M)
    ok = g(r'2xx=(\d+)')
    if not dur or not lat or not ok: out['bad'].append(gc.name); continue
    ns = kv(Path(base + '.nstat')); c0, c1 = usage(Path(base + '.cpu0')), usage(Path(base + '.cpu1'))
    try: peak = int(Path(base + '.peak').read_text().split()[0]) / 2**20
    except (OSError, ValueError, IndexError): peak = None
    threads = Path(base + '.threads').read_text(); assert ('corten-core-' in threads) == (m[3] == 'per'), gc
    runs.append(dict(round=int(m[1]), arm=m[2], mode=m[3], profile=m[4], step=int(m[5]), ok=ok, s5=g(r'5xx=(\d+)'), rps=ok / float(dur[1]),
                     lat_mean=ms(lat[1]), lat_p50=ms(lat[2]), lat_p90=ms(lat[3]), lat_p99=ms(lat[4]), lat_p999=ms(lat[5]),
                     cpu_us=(c1 - c0) / ok if c0 is not None and c1 is not None else None, peak_mib=peak, depth=depth(Path(base + '.ss'), 8080),
                     overflows=ns.get('TcpExtListenOverflows', 0), syn_retrans=ns.get('TcpExtTCPSynRetrans', 0), accepted=ns.get('TcpPassiveOpens', 0),
                     fd0=(Path(base + '.fdsize').read_text().strip() if Path(base + '.fdsize').exists() else None), **idle(base + '.idle'), **split(base, ok)))
print('\nB: plain HTTP (gcannon, 10 s, fresh container): median [min-max]; latency ms; CPU us a request')
bt, br = {}, {}
for mode in ('per', 'default'):
    for prof, step in (('baseline', 1), ('async', 1), ('async', 2), ('stagger', 2)):
        for arm in ARMS:
            g = [x for x in runs if x['mode'] == mode and x['profile'] == prof and x['step'] == step and x['arm'] == arm]
            if not g: continue
            keys = ('rps', 'lat_mean', 'lat_p99', 'lat_p999', 'cpu_us', 'peak_mib', 'idle_mib', 'idle_kernel_kib', 'overflows', 'syn_retrans', 'accepted', 'depth', 's5')
            s = {k: agg([x[k] for x in g]) for k in keys}; bt[f'{mode} {prof} x{step} {arm}'] = dict(n=len(g), **s)
            f = lambda k, p=1: f"{s[k][0]:.{p}f} [{s[k][1]:.{p}f}-{s[k][2]:.{p}f}]" if s[k] else '-'
            print(f"{mode:7} {prof + ' x' + str(step):11} {arm} n={len(g):2} depth {s['depth'][0]:.0f} 2xx/s {f('rps',0)} mean {f('lat_mean',2)} p99 {f('lat_p99',2)} p99.9 {f('lat_p999',2)} "
                  f"cpu {f('cpu_us',2)} peak {f('peak_mib')} idle {f('idle_mib',2)} idle kernel KiB {f('idle_kernel_kib',0)} overflows {f('overflows',0)} synretr {f('syn_retrans',0)} accepted {f('accepted',0)} 5xx {f('s5',0)}")
        sel = lambda x, mo=mode, p=prof, k=step: x['mode'] == mo and x['profile'] == p and x['step'] == k
        for a, b in PAIRS:
            line = []
            for key in ('rps', 'lat_mean', 'lat_p99', 'lat_p999', 'cpu_us', 'user_us', 'sys_us', 'peak_mib', 'idle_mib', 'idle_kernel_kib'):
                pr = paired(runs, key, sel, a, b)
                if pr: br[f'{mode} {prof} x{step} {a}/{b} {key}'] = pr; line.append(f"{key} {show(pr)}")
            print(f"  {a}/{b} {mode} {prof} x{step}: " + '; '.join(line))
out.update(plain_rows=runs, plain_table=bt, plain_ratios=br)
print('\nnot usable:', out['bad'])
(O.parent / 'summary.json').write_text(json.dumps(out, indent=1))
