import json,sys,statistics as st
j=json.load(open(sys.argv[1]))
rows=j['plain_rows']
def get(mode,prof,step,arm,k): return {x['round']:x[k] for x in rows if x['mode']==mode and x['profile']==prof and x['step']==step and x['arm']==arm}
for mode in ('per','default'):
  for prof,step in (('baseline',1),('async',1)):
    a=get(mode,prof,step,'a','rps')
    for arm in 'bcd':
      o=get(mode,prof,step,arm,'rps'); rs=[o[r]/a[r] for r in sorted(a) if r in o]
      print(mode,prof,step,arm,'median ratio %.3f'%st.median(rs),'below a in %d of %d'%(sum(x<1 for x in rs),len(rs)))
