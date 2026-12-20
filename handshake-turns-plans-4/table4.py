"""Markdown tables of the fourth plan's reading, from the summary.json its summarize.py wrote.
Usage: python table4.py <summary.json>. It computes nothing new: the ratios, bounds and the verdict
are summarize.py's, and the medians beside them are of the same rows. Everything it prints is measured."""
import json, statistics as st, sys

j = json.load(open(sys.argv[1])); ROWS = j['sat_rows']
NAME = {'est99_1s': "established p99, first second (ms)", 'readymean': "newcomers' mean time to a finished handshake (ms)", 'readymax': "slowest newcomer (ms)",
        'load_rps': "plain HTTP load (2xx/s)"}
WAS = {('est99_1s', 'default'): 7, ('est99_1s', 'per'): 7, ('readymean', 'per'): 8, ('readymax', 'per'): 8, ('readymean', 'default'): 9, ('readymax', 'default'): 9}


def med(cell, metric, arm):
    v = [x[metric] for x in ROWS if x['mode'] == cell and x['arm'] == arm and x.get(metric) is not None]
    if not v: return '-'
    m = st.median(v); return f'{m:,.0f}' if m >= 1000 else f'{m:.1f}' if m >= 10 else f'{m:.3f}'


def spread(cell, metric, arm):
    v = [x[metric] for x in ROWS if x['mode'] == cell and x['arm'] == arm and x.get(metric) is not None]
    return f'{min(v):,.0f} to {max(v):,.0f}' if v else '-'


def show(b):
    return f"{b['ratio']:.3f} [{b['lo']:.3f}-{b['hi']:.3f}]" if 'ratio' in b else f"no reading (n={b['n']})"


name = lambda c: c.replace('per', '`per_core`')
print('| Gate | Cell | Metric | Base median (lowest to highest) | Head median (lowest to highest) | Head/base: median [bounds] | A/A: median [bounds] | Gate | Reading |')
print('|---:|---|---|---:|---:|---|---|---|---|')
for g in j['gates']:
    print(f"| 10 | C, {name(g['cell'])} | {NAME[g['metric']]} | {med(g['cell'], g['metric'], 'm')} ({spread(g['cell'], g['metric'], 'm')}) | {med(g['cell'], g['metric'], 's')} ({spread(g['cell'], g['metric'], 's')}) | "
          f"{show(g['change'])} | {show(g['aa'])} | lower >= {g['bound']:.2f}, A/A within 1.15 | {g['verdict']} (n={g['change'].get('n')}) |")

print('\n| Cell | Metric, no gate here | Base median | Head median | Head/base: median [bounds] | A/A: median [bounds] | The third plan\'s bound |')
print('|---|---|---:|---:|---|---|---|')
for c in j['checks']:
    if c['metric'] == 'errors':
        print(f"| C, {name(c['cell'])} | newcomers that did not finish | {c['base']} | {c['head']} | | | gate 11: head <= base |")
    else:
        print(f"| C, {name(c['cell'])} | {NAME[c['metric']]} | {med(c['cell'], c['metric'], 'm')} | {med(c['cell'], c['metric'], 's')} | {show(c['change'])} | {show(c['aa'])} | "
              f"gate {WAS[(c['metric'], c['cell'])]}: upper <= {c['bound']:.2f} |")

print('\n| Cell | Metric, no gate | Base median | Rules 1 to 3 alone (`y`) median | Head median | `y`/base: median [bounds] | Head/`y`: median [bounds] |')
print('|---|---|---:|---:|---:|---|---|')
for a in j['alone']:
    print(f"| C, {name(a['cell'])} | {NAME[a['metric']]} | {med(a['cell'], a['metric'], 'm')} | {med(a['cell'], a['metric'], 'y')} | {med(a['cell'], a['metric'], 's')} | "
          f"{show(a['alone_over_base'])} | {show(a['head_over_alone'])} |")
print('\nverdict:', j['verdict'], [g['verdict'] for g in j['gates']], 'not usable:', j['bad'])
