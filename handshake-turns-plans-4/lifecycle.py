"""Provision the single guest (httparena-gap-handshake-turns-4, c-8), run guest.sh detached, poll it, copy
and verify receipts, then delete the droplet and confirm it is absent. The third plan's launcher with this
plan's name, files and time limit, and the copied receipts checked in one pass of the archive (the third's
reread the archive for each file and took 26 minutes at it while the VM waited); watchdog.py deletes the
droplet on its own at the 1.5 h cap.
Usage: python lifecycle.py <staging dir>"""
import datetime as dt, hashlib, json, os, shutil, subprocess as sp, sys, tarfile, time
from pathlib import Path
E=Path(__file__).resolve().parent; S=Path(sys.argv[1]).resolve(); name='httparena-gap-handshake-turns-4'; slug='c-8'; ID=None
HARD_H=1.1    # guest work ends by creation + 1.1 h; copy-off and deletion keep the run under the 1.5 h cap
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
def retry(f,n=6):
 for i in range(n):
  try: return f()
  except (sp.SubprocessError,OSError) as exc: print('copy-off retry',i,repr(exc)[:120],flush=True); time.sleep(15)
 return f()
native=Path(os.environ['SystemRoot'])/'System32/OpenSSH'
sshopt=['-o','BatchMode=yes','-o','ConnectTimeout=12','-o','ServerAliveInterval=15','-o','ServerAliveCountMax=3','-o','StrictHostKeyChecking=accept-new','-o',f'UserKnownHostsFile={str(S/"known_hosts")}','-i',str(Path.home()/'.ssh/id_rsa')]
def ssh(cmd,**kw):return run([native/'ssh.exe',*sshopt,'root@'+ip,cmd],**kw)
def scp(src,dst,timeout=900):return run([native/'scp.exe',*sshopt,*src,dst],timeout=timeout)
files=[S/'corten-base.tar',S/'corten-head.tar',S/'harness.tar',S/'fixture.tar',S/'guest.sh',S/'burst.py',S/'summarize.py']; assert all(p.is_file() for p in files)
(S/'staged.sha256').write_bytes((''.join(f'{digest(p)}  {p.name}\n' for p in files)).encode()); shutil.copyfile(S/'staged.sha256',E/'staged.sha256')
assert not (E/'lifecycle.json').exists(); assert not any(x['name']==name for x in do('droplet','list'))
life={'name':name,'size':slug,'requested_at':now().isoformat(),'phase':'requesting'}; receipt(); ip=None; connected=False
try:
 created=do('droplet','create',name,'--size',slug,'--region','nyc1','--image','ubuntu-26-04-x64','--ssh-keys','56088120','--tag-names','httparena-gap,handshake-turns')[0]; t0=time.monotonic(); ID=created['id']; life.update(id=ID,created=created['created_at'],created_local=now().isoformat(),phase='created'); receipt(); print('Created',ID,flush=True)
 for i in range(60):
  row=do('droplet','get',str(ID))[0]; assert row['name']==name and row['size_slug']==slug and 'httparena-gap' in row['tags']; ip=next((n.get('ip_address') for n in ((row.get('networks') or {}).get('v4') or []) if n.get('type')=='public' and n.get('ip_address')),None)
  if ip and row['status']=='active':break
  time.sleep(3)
 assert ip and row['status']=='active', 'timed out waiting for active guest with public IPv4'; write(E/'created.json',{k:row[k] for k in ('id','name','created_at','size_slug','region','image','tags','vcpus','memory','disk')})
 for i in range(25):
  try: ssh('mkdir -p /root/up/out',timeout=18);connected=True;break
  except (sp.SubprocessError,OSError):time.sleep(3)
 assert connected; scp([*files,S/'staged.sha256'],'root@'+ip+':/root/up/'); life['phase']='running'; life['staged_after_s']=round(time.monotonic()-t0); receipt(); print('Inputs staged after',life['staged_after_s'],'s',flush=True)
 hard=int(HARD_H*3600-(time.monotonic()-t0)); soft=hard-90; assert soft>1800, 'staging took too long'
 try: ssh(f"UP_DEADLINE=$(( $(date +%s) + {soft} )) setsid nohup timeout --kill-after=10s {hard}s bash -c 'cd /root/up && bash guest.sh; echo $? > /root/up/out/guest-exit' > /root/up/nohup.log 2>&1 < /dev/null &",timeout=60)
 except sp.TimeoutExpired: print('launch ssh did not return; checking the guest is running',flush=True)
 assert 'running' in text([native/'ssh.exe',*sshopt,'root@'+ip,"if pgrep -f 'bash guest[.]sh' >/dev/null; then echo running; else echo absent; fi"],timeout=40), 'guest did not start'
 end=time.monotonic()+hard+30; last=''
 while time.monotonic()<end:
  time.sleep(60)
  try: st=text([native/'ssh.exe',*sshopt,'root@'+ip,"cd /root/up; if pgrep -f 'bash guest[.]sh' >/dev/null; then echo running; else echo done; fi; tail -n1 out/guest.log 2>/dev/null | cut -c1-160"],timeout=40).splitlines()
  except (sp.SubprocessError,OSError) as exc: print('poll failed',repr(exc)[:120],flush=True); continue
  if st and st[1:]!=[last]: last=(st[1:] or [''])[0]; print(f'{(time.monotonic()-t0)/3600:.2f}h', ' | '.join(st),flush=True)
  if st and st[0]=='done': break
 life['guest_exit']=text([native/'ssh.exe',*sshopt,'root@'+ip,'cat /root/up/out/guest-exit 2>/dev/null || echo none'],timeout=40).strip()
except BaseException as exc:
 life['error']=repr(exc);print('Run stopped:',repr(exc),flush=True);raise
finally:
 try:
  if connected:
   retry(lambda: ssh("pkill -f 'bash guest[.]sh' || true; cd /root/up && cp -a nohup.log out/ 2>/dev/null; cd /root/up/out && find . -type f ! -name SHA256SUMS -print0 | sort -z | xargs -0 -r sha256sum > SHA256SUMS && cd .. && tar -czf receipts.tgz out && sha256sum receipts.tgz > receipts.sha256",timeout=180))
   retry(lambda: scp(['root@'+ip+':/root/up/receipts.tgz','root@'+ip+':/root/up/receipts.sha256'],str(E),timeout=600)); archive=E/'receipts.tgz'; assert digest(archive)==(E/'receipts.sha256').read_text().split()[0]
   got={}; manifest=None; count=0
   with tarfile.open(archive) as tf:
    for m in tf:
     if not m.isfile(): continue
     data=tf.extractfile(m).read()
     if m.name=='out/SHA256SUMS': manifest=data.decode().splitlines()
     else: got[m.name]=hashlib.sha256(data).hexdigest()
   for line in manifest:
    h,path=line.split('  ',1);assert path.startswith('./') and '..' not in Path(path).parts; assert got['out/'+path[2:]]==h; count+=1
   life.update(archive_sha256=digest(archive),verified_files=count,archive_files_not_in_manifest=len(got)-count);receipt();print('Verified evidence:',count,'files',flush=True)
 finally:
  if ID:
   run(['doctl','compute','droplet','delete',str(ID),'--force'],timeout=120); deleted=now();life['deletion_returned_at']=deleted.isoformat()
   for i in range(12):
    absent=not any(x['id']==ID for x in do('droplet','list'))
    if absent:break
    time.sleep(5)
   life.update(absent_from_droplet_list=absent,droplet_hours=(deleted-dt.datetime.fromisoformat(life['requested_at'])).total_seconds()/3600,droplet_hours_by_created_at=(deleted-dt.datetime.fromisoformat(life['created'].replace('Z','+00:00'))).total_seconds()/3600,phase='destroyed' if absent else 'deletion pending');receipt();assert absent;print('Absent from doctl compute droplet list',ID,'droplet-hours',round(life['droplet_hours'],3),flush=True)
