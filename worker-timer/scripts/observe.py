"""Run the stock harness; save timestamps and independent one-second telemetry."""
import json, os, re, signal, subprocess as sp, sys, threading, time
from pathlib import Path
out=Path(sys.argv[1]); out.mkdir(); name=sys.argv[2]; args=sys.argv[3:]; stop=threading.Event()
cpus=set(map(int,os.environ['REPLICA_SERVER'].split(',')))
state=['validate' if name.startswith('httparena-validate') else '',0,0]
def emit(f,d): f.write(json.dumps({'time':time.time(),**d},separators=(',',':'))+'\n'); f.flush()
def counters():
    lines=Path('/proc/net/netstat').read_text().splitlines(); i=next(i for i,x in enumerate(lines) if x.startswith('TcpExt:')); d=dict(zip(lines[i].split(),lines[i+1].split())); return [int(d[x]) for x in ('ListenOverflows','ListenDrops')]
def snap():
    data={}
    for l in Path('/proc/stat').read_text().splitlines():
        m=re.match(r'cpu(\d+)\s+(.*)',l)
        if m and (k:=int(m[1])) in cpus:
            vals=list(map(int,m[2].split())); data[k]=(sum(vals[:8]), sum(vals[i] for i in (0,1,2,5,6)))
    return data
def collect(f):
    prev=snap(); pid=0; cg=None
    while not stop.wait(1):
        now=snap(); obs={'state':state.copy(),'nstat':counters(),'busy_pct':{k:round(100*(b-prev[k][1])/max(t-prev[k][0],1),2) for k,(t,b) in now.items()}}; prev=now
        try:
            if not cg or not (cg/'cpu.stat').exists():
                p=sp.run(['docker','inspect','-f','{{.State.Pid}}',name],capture_output=True,text=True); pid=int(p.stdout.strip() or 0); cg=None
                if pid:
                    cg=Path('/sys/fs/cgroup')/Path(f'/proc/{pid}/cgroup').read_text().strip().split('::',1)[1].lstrip('/'); obs['listeners']=sp.run(['ss','-lnt','( sport = :8080 or sport = :8081 )'],capture_output=True,text=True).stdout
            if cg:
                obs.update(pid=pid,cpuset=(cg/'cpuset.cpus.effective').read_text().strip(),mem=int((cg/'memory.current').read_text()),limit=(cg/'memory.max').read_text().strip(),cpu_usec=int(dict(l.split() for l in (cg/'cpu.stat').read_text().splitlines())['usage_usec'])); p=cg/'memory.peak'; obs['lifetime_peak']=int(p.read_text()) if p.exists() else None
        except (FileNotFoundError,ValueError,ProcessLookupError): cg=None
        emit(f,obs)
with (out/'mpstat.txt').open('w') as mp,(out/'samples.jsonl').open('w') as sf,(out/'events.jsonl').open('w') as ef,(out/'harness.log').open('w') as log:
    mpstat=sp.Popen(['stdbuf','-oL','mpstat','-P','ALL','1'],stdout=mp); t=threading.Thread(target=collect,args=(sf,)); t.start()
    def event(kind): emit(ef,{'event':kind,'state':state.copy(),'nstat':counters()})
    event('start'); p=sp.Popen(args,stdout=sp.PIPE,stderr=sp.STDOUT,text=True,errors='replace',bufsize=1)
    try:
        for line in p.stdout:
            log.write(line); log.flush(); m=re.match(r'=== [^/]+? / ([\w-]+) / (\d+)c',line); r=re.match(r'\[run (\d+)/',line)
            if m: state[:]=[m[1],int(m[2]),0]; event('profile')
            if r: state[2]=int(r[1]); event('run')
            if line.startswith('[info] CPU ') or line.startswith('=== Best:'): event('window-end' if line.startswith('[info] CPU ') else 'best'); state[2]=0
        rc=p.wait(); event('finish')
    finally: stop.set(); t.join(); mpstat.terminate(); mpstat.wait()
(out/'exit').write_text(str(rc)+'\n'); sys.exit(rc)
