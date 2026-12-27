#!/usr/bin/env python3
"""The two just-in-time compiled servers again, each warmed for a minute before it is read."""
src = open("/opt/i1447/run.py").read()
assert src.rstrip().endswith("\nmain()")
exec(compile(src.rstrip()[: -len("main()")], "run.py", "exec"))
OUTF = f"{OUT}/warm.csv"
with open(OUTF, "w", newline="") as h:
    w = csv.DictWriter(h, FIELDS); w.writeheader()
    for r in range(2):
        for cpus in ORDER[r]:
            for app in (["aspnet-minimal", "spring-boot"] if r == 0 else ["spring-boot", "aspnet-minimal"]):
                try:
                    cid = start(app, CPUS[cpus])
                    for work, raw in WORK.items():
                        load(raw, 60 if work == "json" else 20); u, t = usage(cid), time.monotonic()
                        g, client = load(raw, SECONDS); u, t = usage(cid) - u, time.monotonic() - t
                        bad = sum(v for k, v in g["status"].items() if k != "2xx") + sum(g["errors"].values())
                        rss = int(cg(cid, "memory.current")) / 2**20
                        w.writerow(dict(zip(FIELDS, [r + 1, app, cpus, work, round(g["rps"]), g["latency_us"]["p50"], g["latency_us"]["p99"], g["responses"], bad,
                            round(u / 1e6 / t, 3), round(u / max(1, g["responses"]), 3), round(client, 2), round(rss, 1)]))); h.flush()
                except Exception as e: print("warm", r + 1, app, cpus, "FAILED", str(e)[:300], flush=True)
        print("warm round", r + 1, time.strftime("%T"), flush=True)
stop()