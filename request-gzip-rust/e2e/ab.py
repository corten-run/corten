import sys, statistics as st, collections
rows=[l.split() for l in open(sys.argv[1]) if l.strip()]
d=collections.defaultdict(dict)
for r in rows:
    rnd,arm,resp=int(r[0]),r[1],int(r[2]); cpu=int(r[5])
    d[rnd][arm]=(resp,cpu/resp)
for arm in ('base','ld','rust'):
    v=[d[k][arm] for k in sorted(d) if arm in d[k]]
    print(f"{arm:5} resp {min(x[0] for x in v):,}-{max(x[0] for x in v):,} med {st.median(x[0] for x in v):,.0f}; cpu/resp {min(x[1] for x in v):.2f}-{max(x[1] for x in v):.2f} med {st.median(x[1] for x in v):.2f} us")
for a,b in (('rust','base'),('ld','base'),('rust','ld')):
    rr=[d[k][a][0]/d[k][b][0]-1 for k in sorted(d) if a in d[k] and b in d[k]]
    cc=[d[k][a][1]/d[k][b][1]-1 for k in sorted(d) if a in d[k] and b in d[k]]
    print(f"{a} vs {b}: rate med {100*st.median(rr):+.1f}% ({100*min(rr):+.1f} to {100*max(rr):+.1f}); cpu/resp med {100*st.median(cc):+.1f}% ({100*min(cc):+.1f} to {100*max(cc):+.1f})  per round rate {[round(100*x,1) for x in rr]} cpu {[round(100*x,1) for x in cc]}")
