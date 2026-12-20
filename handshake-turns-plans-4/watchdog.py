"""Independent cap for the handshake-turns droplet. Start it before lifecycle.py, detached. It waits for
lifecycle.json to name the droplet, then deletes that droplet (only that ID, only with this name
and the httparena-gap tag) once 1.5 h have passed since the create request, whatever lifecycle.py
is doing. It exits when the droplet is gone. Usage: python watchdog.py <run dir>"""
import datetime as dt, json, subprocess as sp, sys, time
from pathlib import Path
R = Path(sys.argv[1]).resolve(); NAME = 'httparena-gap-handshake-turns-4'; CAP_H = 1.5
log = (R / 'watchdog.log').open('a', buffering=1)
say = lambda *a: print(dt.datetime.now(dt.timezone.utc).isoformat(timespec='seconds'), *a, file=log)
def droplets():
    return json.loads(sp.run(['doctl', 'compute', 'droplet', 'list', '-o', 'json'], check=True, stdout=sp.PIPE, text=True, timeout=120).stdout)
say('started')
life = None
start = time.monotonic()
while life is None or 'id' not in life:
    p = R / 'lifecycle.json'
    if p.exists():
        try: life = json.loads(p.read_text())
        except ValueError: life = None
        if life and life.get('phase') == 'destroyed': say('already destroyed'); sys.exit(0)
        if life and 'error' in life and 'id' not in life: say('lifecycle stopped before create'); sys.exit(0)
    if time.monotonic() - start > 3 * 3600: say('no droplet named after 3 h; exiting'); sys.exit(0)
    time.sleep(20)
ID = life['id']; t0 = dt.datetime.fromisoformat(life['requested_at']); cap = t0 + dt.timedelta(hours=CAP_H)
say('watching', ID, 'cap', cap.isoformat(timespec='seconds'))
while True:
    try:
        rows = [d for d in droplets() if d['id'] == ID]
    except Exception as exc:  # keep watching through transient API errors
        say('list failed', repr(exc)[:160]); time.sleep(60); continue
    if not rows: say('droplet absent; exiting'); sys.exit(0)
    if dt.datetime.now(dt.timezone.utc) >= cap:
        d = rows[0]
        if d['name'] == NAME and 'httparena-gap' in (d.get('tags') or []):
            say('cap reached; deleting', ID)
            try: sp.run(['doctl', 'compute', 'droplet', 'delete', str(ID), '--force'], check=True, timeout=120)
            except Exception as exc: say('delete failed', repr(exc)[:160])
        else:
            say('droplet', ID, 'does not match name/tag; not touching it'); sys.exit(1)
    time.sleep(60)
