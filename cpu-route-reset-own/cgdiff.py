"""Function-level self and inclusive instruction diff of callgrind dumps, base against head.

usage: cgdiff.py <cg dir> <requests> [--top N] [--touched REGEX]

<cg dir>/<side>/run-<n>/callgrind.2-<thread> are one run's counted-window dumps, one a thread
(written with --compress-strings=no --compress-pos=no). Each run's figures are summed over its
threads and divided by <requests>; a function's figure for a side is the median of its runs.
"""
import argparse, collections, glob, os, re, statistics

ap = argparse.ArgumentParser()
ap.add_argument("dir")
ap.add_argument("requests", type=int)
ap.add_argument("--top", type=int, default=40)
ap.add_argument("--touched", default=r"percent_decod|PercentDecode|router.*Values|Values.*SeqAccess|RequestTarget|PlannedRead|form::de::path_value|ReadOutput")
a = ap.parse_args()


def parse(path):
    selfc, incl = collections.Counter(), collections.Counter()
    fn, call = None, False
    with open(path, encoding="latin1") as f:
        for raw in f:
            s = raw.rstrip("\n")
            if not s:
                continue
            if s.startswith("fn="):
                fn = s[3:]
                continue
            if s.startswith("calls="):
                call = True
                continue
            c = s[0]
            if c.isdigit() or c in "+-*":
                parts = s.split()
                if len(parts) < 2 or fn is None:
                    continue
                ir = int(parts[1])
                if call:
                    incl[fn] += ir
                    call = False
                else:
                    selfc[fn] += ir
                    incl[fn] += ir
    return selfc, incl


def side(name):
    runs = []
    for run in sorted(glob.glob(os.path.join(a.dir, name, "run-*"))):
        selfc, incl = collections.Counter(), collections.Counter()
        for dump in glob.glob(os.path.join(run, "callgrind.2-*")):
            s, i = parse(dump)
            selfc.update(s)
            incl.update(i)
        runs.append((selfc, incl))
    return runs


def median(runs, k, fn):
    return statistics.median(r[k].get(fn, 0) for r in runs) / a.requests


base, head = side("base"), side("head")
print(f"runs: base {len(base)}, head {len(head)}; per request over {a.requests}")
for label, runs in (("base", base), ("head", head)):
    totals = [sum(r[0].values()) / a.requests for r in runs]
    print(f"{label} total per request, each run: " + ", ".join(f"{t:,.1f}" for t in totals) + f"; median {statistics.median(totals):,.1f}")
fns = set()
for r in base + head:
    fns.update(r[0]) ; fns.update(r[1])
rows = []
for fn in fns:
    bs, hs = median(base, 0, fn), median(head, 0, fn)
    bi, hi = median(base, 1, fn), median(head, 1, fn)
    rows.append((fn, bs, hs, bi, hi))
short = lambda s: s if len(s) <= 150 else s[:147] + "..."
print(f"\n## Self instructions per request, largest differences (top {a.top})\n")
print("| Function | Base self | Head self | Difference |\n| --- | ---: | ---: | ---: |")
for fn, bs, hs, bi, hi in sorted(rows, key=lambda r: -abs(r[2] - r[1]))[: a.top]:
    print(f"| `{short(fn)}` | {bs:,.2f} | {hs:,.2f} | {hs - bs:+,.2f} |")
print(f"\n## Inclusive instructions per request, largest differences (top {a.top})\n")
print("| Function | Base inclusive | Head inclusive | Difference |\n| --- | ---: | ---: | ---: |")
for fn, bs, hs, bi, hi in sorted(rows, key=lambda r: -abs(r[4] - r[3]))[: a.top]:
    print(f"| `{short(fn)}` | {bi:,.2f} | {hi:,.2f} | {hi - bi:+,.2f} |")
touched = re.compile(a.touched)
hits = [r for r in rows if touched.search(r[0])]
print(f"\n## Functions matching `{a.touched}` (what the change touches)\n")
if not hits:
    print("None ran in either build's counted window.")
else:
    print("| Function | Base self | Head self | Base inclusive | Head inclusive |\n| --- | ---: | ---: | ---: | ---: |")
    for fn, bs, hs, bi, hi in sorted(hits):
        print(f"| `{short(fn)}` | {bs:,.2f} | {hs:,.2f} | {bi:,.2f} | {hi:,.2f} |")
