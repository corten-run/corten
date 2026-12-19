import re,sys
from pathlib import Path
D=Path(sys.argv[1])/'diag'
def ms(v):
    m=re.match(r'([\d.]+)(us|ms|s)$',v); return float(m[1])*{'us':0.001,'ms':1.0,'s':1000.0}[m[2]] if m else None
def num(v):
    m=re.match(r'([\d.]+)([KM]?)$',v); return float(m[1])*{'':1,'K':1e3,'M':1e6}[m[2]] if m else None
for n in ('d1-a','d1-b','d2-a','d2-b'):
    rows=[w for w in (l.split() for l in (D/f'{n}.timeline').read_text().splitlines()) if len(w)>=9 and re.match(r'[\d.]+s$',w[0])]
    p99=[ms(w[7]) for w in rows]; rps=[num(w[5]) for w in rows]
    first=' '.join(f'{x:.0f}' for x in p99[:40])
    after=sorted(p99[50:]); med=after[len(after)//2]
    hi=[i for i,x in enumerate(p99) if i>=50 and x>1.3*med]
    print(n,'first 40 bins p99 ms:',first)
    print('   after 0.5 s: median bin p99 %.1f, bins above 1.3x median %d of %d at %s; mean req/s first 0.5 s %.0fK, after %.0fK'%(med,len(hi),len(after),[round(i/100,2) for i in hi[:12]],sum(rps[:50])/50/1e3,sum(rps[50:])/len(rps[50:])/1e3))
    bt=(D/f'{n}.bt').read_text()
    bins={}
    for m in re.finditer(r'@at\[([^,]+), (\d+)\]: (\d+)',bt): bins.setdefault(int(m[2]),{})[m[1]]=int(m[3])
    print('   accepts per 10 ms bin (all workers):',' '.join(str(sum(bins[b].values())) for b in sorted(bins)[:30]), '| bins with accepts:',len(bins),'last bin',max(bins))
