"""Markdown tables of a handshake-turns reading, from the summary.json that summarize.py wrote.
Usage: python table.py <summary.json>. It computes nothing new: the ratios, bounds and verdicts are
summarize.py's, and the medians beside them are of the same rows. Everything it prints is measured."""
import json, statistics as st, sys

j = json.load(open(sys.argv[1]))
ROWS = {'A': j['burst_rows'], 'lone': j['lone_rows'], 'C': j['sat_rows']}
NAME = {'est99_1s': "established p99, first second (ms)", 'rps_1s': "established requests begun in that second", 'readymean': "newcomers' mean time to a finished handshake (ms)",
        'readymax': "slowest newcomer (ms)", 'cpu_s': "server CPU seconds", 'peak_mib': "peak memory (MiB)", 'shake50': "lone handshake p50 (ms)",
        'cpu_us': "lone: server CPU a connection (us)", 'load_rps': "plain HTTP load (2xx/s)"}
GATE = {('A', 'est99_1s'): 1, ('A', 'rps_1s'): 2, ('A', 'readymean'): 3, ('A', 'readymax'): 3, ('A', 'cpu_s'): 4, ('A', 'peak_mib'): 5, ('lone', 'shake50'): 6, ('lone', 'cpu_us'): 6,
        ('C', 'est99_1s'): 7, ('C', 'load_rps'): 10}


def sel(case, cell):
    if case == 'A':
        mode, n = cell.split(); return lambda x: x['mode'] == mode and x['burst'] == int(n)
    return lambda x: x['mode'] == cell


def med(case, cell, metric, arm):
    v = [x[metric] for x in ROWS[case] if sel(case, cell)(x) and x['arm'] == arm and x.get(metric) is not None]
    if not v: return '-'
    m = st.median(v); return f'{m:,.0f}' if m >= 1000 else f'{m:.1f}' if m >= 10 else f'{m:.3f}'


def show(b):
    return f"{b['ratio']:.3f} [{b['lo']:.3f}-{b['hi']:.3f}]" if 'ratio' in b else f"no reading (n={b['n']})"


def number(g):
    if g['case'] == 'C' and g['metric'] in ('readymean', 'readymax'): return 8 if g['cell'] == 'per' else 9
    return GATE[(g['case'], g['metric'])]


print('| Gate | Workload, cell | Metric | Base median | Head median | Head/base: median [bounds] | A/A: median [bounds] | Gate | Reading |')
print('|---:|---|---|---:|---:|---|---|---|---|')
for g in sorted((g for g in j['gates'] if g['metric'] != 'errors'), key=lambda g: (number(g), g['case'], g['cell'], g['metric'])):
    cell = g['cell'].replace('per', '`per_core`'); n = g['change'].get('n')
    print(f"| {number(g)} | {g['case']}, {cell} | {NAME[g['metric']]} | {med(g['case'], g['cell'], g['metric'], 'm')} | {med(g['case'], g['cell'], g['metric'], 's')} | "
          f"{show(g['change'])} | {show(g['aa'])} | {'upper <=' if g['side'] == 'le' else 'lower >='} {g['bound']:.2f} | {g['verdict']} (n={n}) |")
for g in j['gates']:
    if g['metric'] == 'errors':
        print(f"| 11 | {g['case']}, {g['cell'].replace('per', '`per_core`')} | newcomers that did not finish | {g['base']} | {g['head']} | | | head <= base | {g['verdict']} |")

print('\n| C, cell | Metric | Base median | Rules 1 to 3 alone (`y`) median | Head median | `y`/base: median [bounds] | Head/`y`: median [bounds] |')
print('|---|---|---:|---:|---:|---|---|')
for a in j['alone']:
    print(f"| {a['cell'].replace('per', '`per_core`')} | {NAME[a['metric']]} | {med('C', a['cell'], a['metric'], 'm')} | {med('C', a['cell'], a['metric'], 'y')} | {med('C', a['cell'], a['metric'], 's')} | "
          f"{show(a['alone_over_base'])} | {show(a['head_over_alone'])} |")
kinds = {}
for g in j['gates']: kinds[g['verdict'].split(' (')[0]] = kinds.get(g['verdict'].split(' (')[0], 0) + 1
print('\nverdict:', j['verdict'], kinds, 'not usable:', j['bad'])
