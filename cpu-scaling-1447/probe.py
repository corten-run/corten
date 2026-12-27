#!/usr/bin/env python3
"""Requests a second at 1, 2, 4 and 8 server CPUs, one host, interleaved rounds."""
import csv, json, os, resource, subprocess, sys, time, urllib.request
ROOT = "/opt/i1447"; OUT = f"{ROOT}/out"; ARENA = f"{ROOT}/arena"; NAME = "i1447-app"
APPS = ["corten", "corten-per-core", "axum", "ntex", "proa", "drogon", "gin", "aspnet-minimal", "express", "fastapi", "spring-boot"]
CPUS = {1: "8", 2: "8-9", 4: "8-11", 8: "8-15"}
ORDER = [[1, 2, 4, 8], [8, 4, 2, 1], [2, 8, 1, 4], [4, 1, 8, 2]]
LOAD_CPUS, THREADS, CONNS = "16-47", 32, 512
WORK = {"json": "json-get.raw", "baseline": "get.raw"}
WARM = {"json": 10, "baseline": 4}
SECONDS = int(os.environ.get("SECONDS_", "8"))
ROUNDS = int(os.environ.get("ROUNDS", "3"))
os.makedirs(OUT, exist_ok=True)

def sh(*a, **k): return subprocess.run(a, check=True, capture_output=True, text=True, **k).stdout.strip()
def stop(): subprocess.run(["docker", "rm", "-f", "-v", NAME], capture_output=True)
def get(path):
    with urllib.request.urlopen("http://127.0.0.1:8080" + path, timeout=5) as r: return r.read()
def cg(cid, f):
    with open(f"/sys/fs/cgroup/system.slice/docker-{cid}.scope/{f}") as h: return h.read()
def usage(cid): return int(next(l.split()[1] for l in cg(cid, "cpu.stat").splitlines() if l.startswith("usage_usec")))

def start(app, cpus):
    stop()
    env = ["-e", "PER_CORE=1"] if app == "corten-per-core" else []
    image = "i1447-corten2"; env = [x for e in ARMS[app] for x in ("-e", e)]
    cid = sh("docker", "run", "-d", "--name", NAME, "--network", "host", "--cpuset-cpus", cpus,
             "--security-opt", "seccomp=unconfined", "--ulimit", "memlock=-1:-1", "--ulimit", "nofile=1048576:1048576",
             "-v", f"{ARENA}/data/dataset.json:/data/dataset.json:ro", "-v", f"{ARENA}/data/static:/data/static:ro",
             "-v", f"{ARENA}/certs:/certs:ro", *env, image)
    for _ in range(240):
        try:
            if get("/baseline11?a=13&b=42").strip() == b"55": break
        except Exception: time.sleep(.25)
    else: raise RuntimeError(f"{app} did not answer")
    time.sleep(1)
    return cid

def load(raw, seconds, conns):
    before = resource.getrusage(resource.RUSAGE_CHILDREN); t = time.monotonic()
    p = subprocess.run(["taskset", "-c", LOAD_CPUS, f"{ROOT}/gcannon/gcannon", "http://127.0.0.1:8080", "--raw", f"{ARENA}/requests/{raw}",
                        "-c", str(conns), "-t", str(THREADS), "-d", f"{seconds}s", "-p", "1", "--json"], capture_output=True, text=True, timeout=seconds + 60)
    wall = time.monotonic() - t; after = resource.getrusage(resource.RUSAGE_CHILDREN)
    if p.returncode: raise RuntimeError(p.stderr[-400:])
    return json.loads(p.stdout), (after.ru_utime + after.ru_stime - before.ru_utime - before.ru_stime) / wall

def expected():
    items = json.load(open(f"{ARENA}/data/dataset.json"))[:50]
    return {"items": [{**i, "total": i["price"] * i["quantity"]} for i in items], "count": len(items)}

def siblings():
    """Work done by CPU 8 while another CPU spins, against alone: a drop names a shared core."""
    code = "import time\nn=0\ne=time.monotonic()+1.5\nwhile time.monotonic()<e: n+=1\nprint(n)"
    def spin(c): return subprocess.Popen(["taskset", "-c", str(c), "python3", "-c", code], stdout=subprocess.PIPE, text=True)
    alone = max(int(spin(8).communicate()[0]) for _ in range(3)); rows = {}
    for other in range(0, 48):
        if other == 8: continue
        a, b = spin(8), spin(other); rows[other] = round(int(a.communicate()[0]) / alone, 3); b.communicate()
    json.dump({"alone": alone, "ratio": rows}, open(f"{OUT}/siblings.json", "w"))
    print("siblings", sorted(rows.items(), key=lambda r: r[1])[:4], flush=True)

ARMS = {"default": [], "per-core": ["PER_CORE=1"], "current-thread": ["RUNTIME=current"], "queue-interval-1": ["GLOBAL_QUEUE_INTERVAL=1"]}
FIELDS = "round arm cpus connections work rps p50_us p99_us responses bad server_cpus cpu_us_per_request".split()
CONN = [64, 128, 256, 512, 1024]
with open(f"{OUT}/probe.csv", "w", newline="") as h:
    w = csv.DictWriter(h, FIELDS); w.writeheader()
    for r in range(3):
        arms = list(ARMS); arms = arms[r:] + arms[:r]
        for cpus in (1, 2):
            for arm in arms:
                if cpus == 2 and arm == "current-thread": continue
                cid = start(arm, CPUS[cpus])
                for work, raw in WORK.items():
                    for c in (CONN if r % 2 == 0 else CONN[::-1]):
                        load(raw, 2, c); u, t = usage(cid), time.monotonic()
                        g, _ = load(raw, 5, c); u, t = usage(cid) - u, time.monotonic() - t
                        bad = sum(v for k, v in g["status"].items() if k != "2xx") + sum(g["errors"].values())
                        w.writerow(dict(zip(FIELDS, [r + 1, arm, cpus, c, work, round(g["rps"]), g["latency_us"]["p50"], g["latency_us"]["p99"], g["responses"], bad,
                            round(u / 1e6 / t, 3), round(u / max(1, g["responses"]), 3)]))); h.flush()
        print("probe round", r + 1, time.strftime("%T"), flush=True)
stop()
subprocess.run(["python3", f"{ROOT}/warm.py"])
open(f"{ROOT}/probe.done", "w").write("done\n")
