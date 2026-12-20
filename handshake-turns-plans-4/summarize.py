"""Read the handshake-turns busy-server receipts against the fourth plan's one gate.
Usage: python summarize.py <out dir>
Arms: m the base, n the base's image again (the A/A's second side), s the head (BASE, AA and HEAD
name others, to read receipts with other arm letters), and y, the head with nothing owed (rules 1
to 3 alone), which is reported and has no gate. For each runtime and metric: the per-round ratio
head/base (and n/m), the median of the rounds' ratios and its one-sided 95% bounds, the j-th
smallest and the (K+1-j)-th smallest, j the smallest rank with P(Binomial(K, 1/2) >= j) <= 5% (the
12th and 5th of 16). The one gate is the plain HTTP load's rate (gate 10 of the third plan). The
established clients' p99 and the newcomers' times and failures are printed beside the bounds the
third plan gated them by, as a check that has no verdict here. q(), rank(), usage(), bounds(),
show(), verdict() and agg() and the reading of a busy-server trial are the third plan's, unchanged.
Prints every figure and writes summary.json beside the receipts' parent. Everything it prints is
measured."""
import json, math, os, re, statistics as st, sys
from pathlib import Path

O = Path(sys.argv[1])
BASE, AA, HEAD = (os.environ.get(k, d) for k, d in (('BASE', 'm'), ('AA', 'n'), ('HEAD', 's')))
ALONE = 'y'
ROUNDS = {'C': 16}; LEAST = {'C': 14}
# (case, metric, side, bound, cell): the head/base ratio's upper bound must be at most `bound`
# ('le'), or its lower bound at least `bound` ('ge'), in every cell of the case, or in `cell` alone.
GATES = [('C', 'load_rps', 'ge', 0.90, None)]
# Reported with no verdict: the third plan's gates 7 to 9, with the bounds it gave them.
CHECKS = [('est99_1s', 'le', 1.00, None), ('readymean', 'le', 1.25, 'per'), ('readymax', 'le', 1.75, 'per'), ('readymean', 'le', 1.75, 'default'), ('readymax', 'le', 2.50, 'default')]


def q(x, k):
    x = sorted(x); return x[max(0, math.ceil(k * len(x)) - 1)]


def rank(k):
    """The smallest j with P(Binomial(k, 1/2) >= j) <= 5%, or None when no rank has it."""
    tail = 0
    for j in range(k, 0, -1):
        tail += math.comb(k, j) / 2 ** k
        if tail > .05: return j + 1 if j < k else None
    return 1


def usage(p):
    return next(int(l.split()[1]) for l in p.read_text().splitlines() if l.startswith('usage_usec'))


def bounds(rows, key, sel, a, b, case):
    """The ratio a/b of `key` over the rounds where both arms have a reading."""
    per = []
    for r in sorted({x['round'] for x in rows}):
        x = [z[key] for z in rows if z['round'] == r and sel(z) and z['arm'] == a]
        y = [z[key] for z in rows if z['round'] == r and sel(z) and z['arm'] == b]
        if len(x) == 1 and len(y) == 1 and x[0] and y[0]: per.append(x[0] / y[0])
    k = len(per); j = rank(k) if k >= LEAST[case] else None
    if j is None: return dict(n=k)
    per.sort(); return dict(n=k, ratio=st.median(per), lo=per[k - j], hi=per[j - 1])


def show(b):
    return f"{b['ratio']:.3f} [{b['lo']:.3f}-{b['hi']:.3f}] n={b['n']}" if 'ratio' in b else f"no reading (n={b['n']})"


def verdict(side, bound, change, aa, claim=None):
    if 'ratio' not in change or 'ratio' not in aa: return 'not decided (no reading)'
    t = claim or max(1.15, bound, 1 / bound)
    if not (1 / t <= aa['lo'] and aa['hi'] <= t): return f'not decided (A/A outside a factor {t:.2f} of 1)'
    if side == 'le': return 'pass' if change['hi'] <= bound and (not claim or change['hi'] < aa['lo']) else 'MISS'
    return 'pass' if change['lo'] >= bound and (not claim or change['lo'] > aa['hi']) else 'MISS'


def agg(v):
    v = [x for x in v if x is not None]; return (st.median(v), min(v), max(v)) if v else None


out = dict(bad=[], gates=[], checks=[]); cells = {}
# C: the 1,024 burst on a busy server
sat = []
for d in sorted((O / 'sat').iterdir()) if (O / 'sat').is_dir() else []:
    r, arm, mode = d.name.split('-')
    if not (d / 'ok').exists() or (d / 'burst.json').stat().st_size == 0:
        out['bad'].append('sat/' + d.name); continue
    b = json.loads((d / 'burst.json').read_text()); t0 = b['release']
    arr = [z for p in b['dial_timings'] for z in p[2]]; err = [e for p in b['dial_timings'] for e in p[3]]
    assert ('corten-core-' in (d / 'threads.txt').read_text()) == (mode == 'per'), d
    ready = [(x[0] - t0) * 1000 for x in arr]
    pre = [ms for t, ms in b['latency'] if t < t0]; w1 = [ms for t, ms in b['latency'] if t0 <= t < t0 + 1]
    wall = float((d / 't1').read_text()) - float((d / 't0').read_text())
    g = (d / 'gc').read_text(errors='replace'); ok = re.search(r'2xx=(\d+)', g); dur = re.search(r'requests in ([\d.]+)s', g)
    sat.append(dict(round=int(r[1:]), arm=arm, mode=mode, seed=b.get('seed'), errors=len(err), busy=(usage(d / 'cpu1') - usage(d / 'cpu0')) / 1e6 / wall,
                    outlasted=(d / 'load-outlasted').exists(), load_rps=int(ok[1]) / float(dur[1]) if ok and dur else None,
                    pre99=q(pre, .99), est50_1s=q(w1, .5), est99_1s=q(w1, .99), estmax_1s=max(w1), readymean=st.fmean(ready), ready50=q(ready, .5), readymax=max(ready)))
print('C: 1,024 newcomers while plain HTTP load keeps the server busy; ms; trials', len(sat), 'not finished', out['bad'])
for mode in ('default', 'per'):
    sel = lambda x, m=mode: x['mode'] == m
    for arm in (BASE, AA, HEAD, ALONE):
        g = [x for x in sat if sel(x) and x['arm'] == arm]
        if not g: continue
        s = {k: agg([x[k] for x in g]) for k in ('busy', 'load_rps', 'pre99', 'est50_1s', 'est99_1s', 'estmax_1s', 'readymean', 'ready50', 'readymax')}
        f = lambda k, p=1: f"{s[k][0]:.{p}f} [{s[k][1]:.{p}f}-{s[k][2]:.{p}f}]" if s[k] else '-'
        print(f"{mode:7} {arm} n={len(g)} load outlasted {sum(x['outlasted'] for x in g)} errors {sum(x['errors'] for x in g)} server CPUs busy {f('busy', 2)} load 2xx/s {f('load_rps', 0)} | "
              f"established before p99 {f('pre99')} | burst p50 {f('est50_1s', 2)} p99 {f('est99_1s')} max {f('estmax_1s')} | newcomers ready mean {f('readymean')} p50 {f('ready50')} max {f('readymax')}")
    cells[('C', mode)] = (sat, sel)
    errs = {arm: sum(x['errors'] for x in sat if sel(x) and x['arm'] == arm) for arm in (BASE, HEAD)}
    out['checks'].append(dict(case='C', cell=mode, metric='errors', head=errs[HEAD], base=errs[BASE]))
    if any(not x['outlasted'] for x in sat if sel(x)): print(f'  {mode}: the load ended before the burst in a trial')

print(f'\ngate: head/base ({HEAD}/{BASE}) and the A/A ({AA}/{BASE}): median of the rounds\' ratios [one-sided 95% bounds]')
for (case, cell), (data, sel) in cells.items():
    for c, metric, side, bound, only in GATES:
        if c != case or only not in (None, cell): continue
        change, aa = bounds(data, metric, sel, HEAD, BASE, case), bounds(data, metric, sel, AA, BASE, case)
        v = verdict(side, bound, change, aa)
        out['gates'].append(dict(case=case, cell=cell, metric=metric, side=side, bound=bound, change=change, aa=aa, verdict=v))
        print(f"{case:4} {cell:13} {metric:10} {'upper <=' if side == 'le' else 'lower >='} {bound:.2f}: change {show(change)}; A/A {show(aa)}: {v}")
print('\nreported, no gate and no verdict: the third plan\'s gates 7 to 9 on these trials, beside the bound it gave each')
for (case, cell), (data, sel) in cells.items():
    for metric, side, bound, only in CHECKS:
        if only not in (None, cell): continue
        change, aa = bounds(data, metric, sel, HEAD, BASE, case), bounds(data, metric, sel, AA, BASE, case)
        out['checks'].append(dict(case=case, cell=cell, metric=metric, side=side, bound=bound, change=change, aa=aa))
        print(f"{case:4} {cell:13} {metric:10} (third plan: {'upper <=' if side == 'le' else 'lower >='} {bound:.2f}): change {show(change)}; A/A {show(aa)}")
for g in out['checks']:
    if g['metric'] == 'errors': print(f"{g['case']:4} {g['cell']:13} newcomers that did not finish: head {g['head']}, base {g['base']}")
print(f'\nreported, no gate: rules 1 to 3 alone ({ALONE}), against the base and the head against it')
out['alone'] = []
for mode in ('default', 'per'):
    data, sel = cells[('C', mode)]
    for metric in ('est99_1s', 'readymean', 'readymax', 'load_rps'):
        a, b = bounds(data, metric, sel, ALONE, BASE, 'C'), bounds(data, metric, sel, HEAD, ALONE, 'C')
        out['alone'].append(dict(cell=mode, metric=metric, alone_over_base=a, head_over_alone=b))
        print(f"C    {mode:13} {metric:10} {ALONE}/{BASE} {show(a)}; {HEAD}/{ALONE} {show(b)}")
kinds = sorted({g['verdict'].split(' (')[0] for g in out['gates']})
out['verdict'] = 'pass' if kinds == ['pass'] else 'MISS' if 'MISS' in kinds else 'not decided'
print('\nnot usable:', out['bad']); print('verdict:', out['verdict'], {k: sum(g['verdict'].startswith(k) for g in out['gates']) for k in kinds})
out.update(sat_rows=sat)
(O.parent / 'summary.json').write_text(json.dumps(out, indent=1))
