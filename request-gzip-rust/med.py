import sys, statistics, collections
for path in sys.argv[1:]:
    d = collections.defaultdict(list); sizes = {}
    for line in open(path):
        p = line.split()
        if p[:1] == ['cpu']: d[p[2]].append(float(p[3]))
        if p[:1] == ['bytes']: sizes[p[1]] = line.split('mean')[1].strip()
    print('==', path)
    ref = statistics.median(d['ld-1']) if 'ld-1' in d else None
    for k, v in d.items():
        m = statistics.median(v)
        print(f"{k:10} bytes {sizes.get(k,''):>8}  median {m:7.3f} us  range {min(v):.3f}-{max(v):.3f}  n={len(v)}" + (f"  vs ld-1 {100*(m/ref-1):+.1f}%" if ref else ''))
