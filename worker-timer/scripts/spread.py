"""Connection and CPU spread across a server's threads, sampled every 2 s while a benchmark runs.
Usage: python3 -I spread.py <out.jsonl> <container name>
Each line: per-thread CPU ticks (utime+stime) and, for each epoll instance the process holds, how
many descriptors it watches (a tokio worker's sockets; listener and wake fds are a few more)."""
import json, os, subprocess as sp, sys, time
from pathlib import Path
out = Path(sys.argv[1]); name = sys.argv[2]
def pid_of():
    p = sp.run(['docker', 'inspect', '-f', '{{.State.Pid}}', name], capture_output=True, text=True)
    try: return int(p.stdout.strip() or 0)
    except ValueError: return 0
with out.open('w') as f:
    pid = 0; epolls = None; seen = -1; rings = 0
    while True:
        if not pid or not Path(f'/proc/{pid}').exists():
            pid = pid_of(); epolls = None; seen = -1
        rec = {'time': time.time(), 'pid': pid}
        if pid:
            try:
                threads = {}
                for t in os.listdir(f'/proc/{pid}/task'):
                    try:
                        s = Path(f'/proc/{pid}/task/{t}/stat').read_text()
                        comm = s[s.index('(') + 1:s.rindex(')')]; rest = s[s.rindex(')') + 2:].split()
                        threads[t] = [comm, int(rest[11]) + int(rest[12]), int(rest[36])]
                    except (FileNotFoundError, ProcessLookupError, ValueError, IndexError): pass
                rec['threads'] = threads
                if len(threads) != seen: epolls = None; seen = len(threads)
                if epolls is None:
                    # Found once a container: the workers make their epoll and io_uring instances at start.
                    epolls = []; rings = 0
                    for fd in os.listdir(f'/proc/{pid}/fd'):
                        try:
                            link = os.readlink(f'/proc/{pid}/fd/{fd}')
                            if link == 'anon_inode:[eventpoll]': epolls.append(fd)
                            elif link == 'anon_inode:[io_uring]': rings += 1
                        except OSError: pass
                counts = {}
                for fd in epolls:
                    try: counts[fd] = sum(1 for l in Path(f'/proc/{pid}/fdinfo/{fd}').read_text().splitlines() if l.startswith('tfd:'))
                    except OSError: pass
                rec['epoll'] = counts
                rec['rings'] = rings
            except (FileNotFoundError, ProcessLookupError, OSError) as e:
                rec['error'] = repr(e); pid = 0
        f.write(json.dumps(rec, separators=(',', ':')) + '\n'); f.flush()
        time.sleep(2)
