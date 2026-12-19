"""Independent cap for the confidence run's droplets. Start it before lifecycle.py, detached. Once
2.9 h have passed since lifecycle.json's first request, it deletes every droplet named
httparena-gap-fd-pregrow-3 with the httparena-gap tag, whatever lifecycle.py is doing. It exits
when lifecycle.json says destroyed and no such droplet is listed. Usage: python watchdog.py <run dir>"""
import datetime as dt, json, subprocess as sp, sys, time
from pathlib import Path
R = Path(sys.argv[1]).resolve(); NAME = 'httparena-gap-fd-pregrow-3'; CAP_H = 2.9
log = (R / 'watchdog.log').open('a', buffering=1)
say = lambda *a: print(dt.datetime.now(dt.timezone.utc).isoformat(timespec='seconds'), *a, file=log)
def mine():
    rows = json.loads(sp.run(['doctl', 'compute', 'droplet', 'list', '-o', 'json'], check=True, stdout=sp.PIPE, text=True, timeout=120).stdout)
    return [d for d in rows if d['name'] == NAME and 'httparena-gap' in (d.get('tags') or [])]
say('started')
start = time.monotonic(); life = None
while life is None:
    p = R / 'lifecycle.json'
    if p.exists():
        try: life = json.loads(p.read_text())
        except ValueError: life = None
    if time.monotonic() - start > 3 * 3600: say('no lifecycle after 3 h; exiting'); sys.exit(0)
    time.sleep(20)
cap = dt.datetime.fromisoformat(life['requested_at']) + dt.timedelta(hours=CAP_H)
say('cap', cap.isoformat(timespec='seconds'))
while True:
    try:
        rows = mine(); life = json.loads((R / 'lifecycle.json').read_text())
    except Exception as exc:
        say('check failed', repr(exc)[:160]); time.sleep(60); continue
    if not rows and life.get('phase') == 'destroyed': say('no droplet and destroyed; exiting'); sys.exit(0)
    if rows and dt.datetime.now(dt.timezone.utc) >= cap:
        for d in rows:
            say('cap reached; deleting', d['id'])
            try: sp.run(['doctl', 'compute', 'droplet', 'delete', str(d['id']), '--force'], check=True, timeout=120)
            except Exception as exc: say('delete failed', repr(exc)[:160])
    time.sleep(60)
