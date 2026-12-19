"""Confidence run: provision httparena-gap-fd-pregrow-3 (c-8), trying for a Skylake-class host (a
Xeon Platinum 81xx, Gold 61xx or 51xx, Silver 41xx: the first Xeon Scalable generation, as the
8168 of run 1) up to 6 times, each try created, its lscpu read and, if it is not one, deleted and
confirmed absent before the next. Every try is logged with its CPU model and minutes. With none
after 6, the sixth is used. Then run guest.sh detached, poll it, copy and verify receipts, delete
the droplet and confirm it is absent. watchdog.py deletes any droplet of this name on its own at
the 2.9 h cap from the first request. Usage: python lifecycle.py <staging dir>"""
import datetime as dt, hashlib, json, os, re, shutil, subprocess as sp, sys, tarfile, time
from pathlib import Path
E=Path(__file__).resolve().parent; S=Path(sys.argv[1]).resolve(); name='httparena-gap-fd-pregrow-3'; slug='c-8'; ID=None
TOTAL_H=2.6   # guest work ends by the first request + 2.6 h; copy-off and deletion keep the run under the 3.0 h cap
TRIES=6
SKYLAKE=re.compile(r'Xeon\(R\) (Platinum 81\d\d|Gold [65]1\d\d|Silver 41\d\d)')
now=lambda:dt.datetime.now(dt.timezone.utc)
def run(argv,**kw):return sp.run([str(x) for x in argv],check=True,**kw)
def text(argv,**kw):return run(argv,stdout=sp.PIPE,text=True,**kw).stdout
def do(*args):return json.loads(text(['doctl','compute',*args,'-o','json'],timeout=120))
def digest(p):
 h=hashlib.sha256()
 with p.open('rb') as f:
  for b in iter(lambda:f.read(1048576),b''): h.update(b)
 return h.hexdigest()
def write(p,obj): p.write_text(json.dumps(obj,indent=2)+'\n')
def receipt():write(E/'lifecycle.json',life)
def say(*a):print(now().isoformat(timespec='seconds'),*a,flush=True)
def retry(f,n=6):
 for i in range(n):
  try: return f()
  except (sp.SubprocessError,OSError) as exc: say('copy-off retry',i,repr(exc)[:120]); time.sleep(15)
 return f()
native=Path(os.environ['OPENSSH_DIR'])  # redacted: the folder holding ssh.exe and scp.exe
known=None
def sshopt():return ['-o','BatchMode=yes','-o','ConnectTimeout=12','-o','ServerAliveInterval=15','-o','ServerAliveCountMax=3','-o','StrictHostKeyChecking=accept-new','-o',f'UserKnownHostsFile={known}','-i',os.environ['SSH_KEY']]
def ssh(cmd,**kw):return run([native/'ssh.exe',*sshopt(),'root@'+ip,cmd],**kw)
def sshtext(cmd,**kw):return text([native/'ssh.exe',*sshopt(),'root@'+ip,cmd],**kw)
def scp(src,dst,timeout=900):return run([native/'scp.exe',*sshopt(),*src,dst],timeout=timeout)
def delete(i):
 run(['doctl','compute','droplet','delete',str(i),'--force'],timeout=120)
 for _ in range(24):
  if not any(x['id']==i for x in do('droplet','list')): return True
  time.sleep(5)
 return False
files=[S/'images.tar.gz',S/'fixture.tar',S/'guest.sh']; assert all(p.is_file() for p in files)
(S/'staged.sha256').write_bytes((''.join(f'{digest(p)}  {p.name}\n' for p in files)).encode()); shutil.copyfile(S/'staged.sha256',E/'staged.sha256')
assert not (E/'lifecycle.json').exists(); assert not any(x['name']==name for x in do('droplet','list'))
first=now(); life={'name':name,'size':slug,'requested_at':first.isoformat(),'phase':'requesting','tries':[]}; receipt(); ip=None; connected=False
try:
 for t in range(1,TRIES+1):
  known=str(S/f'known_hosts-{t}'); Path(known).write_text('')
  asked=now(); ip=None; connected=False
  created=do('droplet','create',name,'--size',slug,'--region','nyc1','--image','ubuntu-26-04-x64','--ssh-keys',os.environ['DO_SSH_KEY_ID'],'--tag-names','httparena-gap,fd-pregrow')[0]; ID=created['id']; t0=time.monotonic()
  life.update(id=ID,created=created['created_at'],phase=f'try {t}'); receipt(); say('try',t,'created',ID)
  for i in range(60):
   row=do('droplet','get',str(ID))[0]; assert row['name']==name and row['size_slug']==slug and 'httparena-gap' in row['tags']; ip=next((n.get('ip_address') for n in ((row.get('networks') or {}).get('v4') or []) if n.get('type')=='public' and n.get('ip_address')),None)
   if ip and row['status']=='active':break
   time.sleep(3)
  assert ip and row['status']=='active', 'timed out waiting for active guest with public IPv4'
  for i in range(25):
   try: ssh('mkdir -p /root/up/out',timeout=18);connected=True;break
   except (sp.SubprocessError,OSError):time.sleep(3)
  assert connected
  model=sshtext("lscpu | sed -n 's/^Model name: *//p'",timeout=40).strip()
  keep=bool(SKYLAKE.search(model)) or t==TRIES
  entry={'try':t,'id':ID,'model':model,'skylake':bool(SKYLAKE.search(model)),'asked':asked.isoformat(),'decided':now().isoformat(),'minutes_to_decide':round((now()-asked).total_seconds()/60,2)}
  if keep:
   life['tries'].append(entry); receipt(); say('try',t,model,'kept'); write(E/'created.json',{k:row[k] for k in ('id','name','created_at','size_slug','region','image','tags','vcpus','memory','disk')}); break
  gone=delete(ID); entry.update(deleted_at=now().isoformat(),absent=gone,minutes=round((now()-asked).total_seconds()/60,2)); life['tries'].append(entry); receipt(); say('try',t,model,'deleted, absent',gone); ID=None
  assert gone, 'a try droplet is not absent after deletion'
 scp([*files,S/'staged.sha256'],'root@'+ip+':/root/up/'); life['phase']='running'; life['staged_at']=now().isoformat(); receipt(); say('inputs staged')
 hard=int(TOTAL_H*3600-(now()-first).total_seconds()); soft=hard-90; assert soft>3600, 'too little time left for 12 rounds'
 try: ssh(f"UP_DEADLINE=$(( $(date +%s) + {soft} )) setsid nohup timeout --kill-after=10s {hard}s bash -c 'cd /root/up && bash guest.sh; echo $? > /root/up/out/guest-exit' > /root/up/nohup.log 2>&1 < /dev/null &",timeout=60)
 except sp.TimeoutExpired: say('launch ssh did not return; checking the guest is running')
 assert 'running' in sshtext("if pgrep -f 'bash guest[.]sh' >/dev/null; then echo running; else echo absent; fi",timeout=40), 'guest did not start'
 end=time.monotonic()+hard+30; last=''
 while time.monotonic()<end:
  time.sleep(60)
  try: st=sshtext("cd /root/up; if pgrep -f 'bash guest[.]sh' >/dev/null; then echo running; else echo done; fi; tail -n1 out/guest.log 2>/dev/null | cut -c1-160",timeout=40).splitlines()
  except (sp.SubprocessError,OSError) as exc: say('poll failed',repr(exc)[:120]); continue
  if st and st[1:]!=[last]: last=(st[1:] or [''])[0]; say(' | '.join(st))
  if st and st[0]=='done': break
 life['guest_exit']=sshtext('cat /root/up/out/guest-exit 2>/dev/null || echo none',timeout=40).strip()
except BaseException as exc:
 life['error']=repr(exc);say('Run stopped:',repr(exc));raise
finally:
 try:
  if connected and ID:
   retry(lambda: ssh("pkill -f 'bash guest[.]sh' || true; cd /root/up && cp -a nohup.log out/ 2>/dev/null; cd /root/up/out && find . -type f ! -name SHA256SUMS -print0 | sort -z | xargs -0 -r sha256sum > SHA256SUMS && cd .. && tar -czf receipts.tgz out && sha256sum receipts.tgz > receipts.sha256",timeout=300))
   retry(lambda: scp(['root@'+ip+':/root/up/receipts.tgz','root@'+ip+':/root/up/receipts.sha256'],str(E),timeout=900)); archive=E/'receipts.tgz'; assert digest(archive)==(E/'receipts.sha256').read_text().split()[0]
   with tarfile.open(archive) as tf:
    sums={}; manifest=None; count=0
    for m in tf:
     if m.isfile():
      data=tf.extractfile(m).read(); sums[m.name]=hashlib.sha256(data).hexdigest()
      if m.name=='out/SHA256SUMS': manifest=data.decode().splitlines()
    for line in manifest:
     h,path=line.split('  ',1);assert path.startswith('./') and '..' not in Path(path).parts; assert sums['out/'+path[2:]]==h; count+=1
   life.update(archive_sha256=digest(archive),verified_files=count);receipt();say('Verified evidence:',count,'files')
 finally:
  if ID:
   gone=delete(ID); deleted=now(); life.update(deletion_returned_at=deleted.isoformat(),absent_from_droplet_list=gone,droplet_hours_total=(deleted-first).total_seconds()/3600,phase='destroyed' if gone else 'deletion pending');receipt();assert gone;say('Absent from doctl compute droplet list',ID,'hours since first request',round(life['droplet_hours_total'],3))
  else:
   life.update(phase='destroyed' if not any(x['name']==name for x in do('droplet','list')) else 'deletion pending'); receipt()
