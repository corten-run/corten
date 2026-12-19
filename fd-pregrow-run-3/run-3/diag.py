"""Read the confidence run's mechanism diagnostics: out/diag/d<n>-<arm>.timeline (gcannon's timeline
in 10 ms bins) and .bt (bpftrace: accepts per worker, and per worker per 10 ms bin from the first
accept). Prints, per trial, the accepts per worker, the time by which 99% of connections were
accepted, and the timeline's p99 over the first 200 ms against the rest. Usage: python -I diag.py <out>"""
import json, re, sys
from pathlib import Path
O = Path(sys.argv[1]); D = O / 'diag'


def ms(v):
    m = re.match(r'([\d.]+)(us|ms|s)$', v)
    return float(m[1]) * {'us': 0.001, 'ms': 1.0, 's': 1000.0}[m[2]] if m else None


def num(v):
    m = re.match(r'([\d.]+)([KM]?)$', v)
    return float(m[1]) * {'': 1, 'K': 1e3, 'M': 1e6}[m[2]] if m else None


res = {}
for tl in sorted(D.glob('d*.timeline')):
    name = tl.stem
    rows = []
    for line in tl.read_text(errors='replace').splitlines():
        w = line.split()
        if len(w) >= 9 and re.match(r'[\d.]+s$', w[0]):
            # gcannon prints the time to 0.1 s; at 10 ms bins the row's place gives it.
            rows.append(dict(t=(len(rows) + 1) * 0.01, active=num(w[1]), opened=num(w[3]), rps=num(w[5]), p50=ms(w[6]), p99=ms(w[7]), p999=ms(w[8])))
    bt = (D / f'{name}.bt').read_text(errors='replace') if (D / f'{name}.bt').exists() else ''
    acc = {m[1]: int(m[2]) for m in re.finditer(r'@accepted\[([^\]]+)\]: (\d+)', bt)}
    bins = {}
    for m in re.finditer(r'@at\[([^,]+), (\d+)\]: (\d+)', bt):
        bins[int(m[2])] = bins.get(int(m[2]), 0) + int(m[3])
    total = sum(acc.values()); cum = 0; t99 = None
    for b in sorted(bins):
        cum += bins[b]
        if t99 is None and total and cum >= 0.99 * total: t99 = (b + 1) * 10
    early = [r for r in rows if r['t'] <= 0.2 and r['p99'] is not None]; late = [r for r in rows if r['t'] > 0.2 and r['p99'] is not None]
    mx = lambda rs, k: max((r[k] for r in rs), default=None)
    worst = sorted(rows, key=lambda r: -(r['p99'] or 0))[:5]
    res[name] = dict(accepted=acc, accepted_total=total, accept_bins=len(bins), ms_to_99pct_accepted=t99, timeline_rows=len(rows),
                     p99_max_first_200ms=mx(early, 'p99'), p99_max_after=mx(late, 'p99'), p999_max_first_200ms=mx(early, 'p999'), p999_max_after=mx(late, 'p999'),
                     worst_p99_bins=[(r['t'], r['p99'], r['active']) for r in worst])
    print(name, json.dumps(res[name]))
(O.parent / 'diag.json').write_text(json.dumps(res, indent=1))
