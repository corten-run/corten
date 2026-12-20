"""Choice 34's synchronized burst on this host's placement: 192 established HTTPS clients request
JSON from one CPU while one process on each other client CPU opens its share of `burst` TLS
connections at a common release. Each newcomer process makes its sockets before the release,
issues every connect in one loop when released, then completes TCP and TLS for each, so the
SYNs arrive together as Choice 34's 32 generator CPUs sent them, not spread by the slower
handshakes of a smaller client. Usage: python3 -I burst.py <out dir> <burst> <main cpu> <cpus> <seed>
(the seed orders the established clients' first requests and the pauses between their requests)
Writes burst.json (release, each newcomer's dial timings, each established request's start and
latency, observer lag) and /proc/net/netstat before and after."""
import asyncio, errno, json, multiprocessing as mp, os, random, socket, ssl, sys, time
from pathlib import Path

PORT = 8081

def context():
    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT); ctx.check_hostname = False; ctx.verify_mode = ssl.CERT_NONE
    return ctx  # loopback-only benchmark fixture

def client(i, count, cpu, go, ready, finish, reports):
    os.sched_setaffinity(0, {cpu}); ctx = context()
    socks = [socket.socket() for _ in range(count)]
    for s in socks: s.setblocking(False)
    ready.put(i); go.wait(); wake = time.monotonic(); starts = []
    for s in socks:
        starts.append(time.monotonic()); r = s.connect_ex(('127.0.0.1', PORT))
        assert r in (0, errno.EINPROGRESS), r
    async def finish_one(s, t):
        loop = asyncio.get_running_loop(); fut = loop.create_future()
        loop.add_writer(s.fileno(), lambda: fut.done() or fut.set_result(None))
        try: await asyncio.wait_for(fut, 40)
        finally: loop.remove_writer(s.fileno())
        e = s.getsockopt(socket.SOL_SOCKET, socket.SO_ERROR)
        if e: raise OSError(e, os.strerror(e))
        tcp = time.monotonic()
        r, w = await asyncio.wait_for(asyncio.open_connection(sock=s, ssl=ctx, server_hostname='localhost'), 40)
        return w, time.monotonic(), w.get_extra_info('sockname')[1], w.get_extra_info('ssl_object').version(), t, tcp
    async def run():
        rr = await asyncio.gather(*(finish_one(s, t) for s, t in zip(socks, starts)), return_exceptions=True)
        reports.put((i, wake, [x[1:] for x in rr if not isinstance(x, BaseException)], [repr(x) for x in rr if isinstance(x, BaseException)], starts[-1] - wake))
        await asyncio.to_thread(finish.wait)
        for x in rr:
            if not isinstance(x, BaseException): x[0].transport.abort()
    asyncio.run(run())

async def main():
    out, burst, main_cpu, cpus, seed = sys.argv[1:]; out = Path(out); burst = int(burst); cpus = [int(c) for c in cpus.split(',')]
    os.sched_setaffinity(0, {int(main_cpu)}); procs = len(cpus)
    ctx = context(); fork = mp.get_context('fork'); ready = fork.Queue(); reports = fork.Queue(); go = fork.Event(); finish = fork.Event()
    counts = [burst // procs + (i < burst % procs) for i in range(procs)]
    ps = [fork.Process(target=client, args=(i, counts[i], cpus[i], go, ready, finish, reports)) for i in range(procs)]
    for p in ps: p.start()
    try:
        for p in ps: ready.get(timeout=20)
        async def conn(): return await asyncio.open_connection('127.0.0.1', PORT, ssl=ctx, server_hostname='localhost')
        peers = await asyncio.gather(*(conn() for _ in range(192))); rng = random.Random(int(seed)); samples = []; lag = []
        await asyncio.sleep(1.0)  # let the established clients settle before the window
        start = time.monotonic() + .8; release_at = None; done = []; stop_at = start + 25
        async def release():
            nonlocal release_at, stop_at
            await asyncio.sleep(max(0, start - time.monotonic()))
            (out / 'net-before').write_bytes(Path('/proc/net/netstat').read_bytes())
            release_at = time.monotonic(); go.set()
            while len(done) < procs:
                try: done.append(reports.get_nowait())
                except Exception: await asyncio.sleep(.01)
            stop_at = max(release_at + 3, time.monotonic() + 1)
        async def timer():
            while time.monotonic() < stop_at:
                t = time.monotonic() + .01; await asyncio.sleep(.01); lag.append((time.monotonic() - t) * 1000)
        async def loop(r, w):
            await asyncio.sleep(rng.random() * .05)
            while time.monotonic() < stop_at:
                t = time.monotonic(); w.write(b'GET /json/10?m=2 HTTP/1.1\r\nHost: localhost:8081\r\n\r\n'); await w.drain()
                h = await asyncio.wait_for(r.readuntil(b'\r\n\r\n'), 30)
                n = next(int(l.split(b':', 1)[1]) for l in h.lower().splitlines() if l.startswith(b'content-length:'))
                b = await r.readexactly(n); assert b' 200 ' in h.splitlines()[0] and b'"count":10' in b
                samples.append((t, (time.monotonic() - t) * 1000)); await asyncio.sleep(.02 + rng.random() * .02)
        await asyncio.gather(release(), timer(), *(loop(*p) for p in peers))
        (out / 'net-after').write_bytes(Path('/proc/net/netstat').read_bytes())
        (out / 'burst.json').write_text(json.dumps(dict(burst=burst, seed=int(seed), release=release_at, procs=procs, dial_timings=done, latency=samples, observer_lag=lag)))
        for _, w in peers: w.transport.abort()
    finally:
        finish.set(); go.set()
        for p in ps:
            p.join(timeout=2)
            if p.is_alive(): p.terminate(); p.join()

if __name__ == '__main__': asyncio.run(main())
