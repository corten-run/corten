"""Summarize a timer-perwait guest's rounds (scale-timer's summarize.py: arms and profiles read from the
runs, the CPU split into user and system, and the server CPUs' interrupt counts a request).
Usage: python3 summarize.py <out dir>. Prints tables (measured) and writes <out>/summary.json."""
import json
import math
import re
import statistics as st
import sys
from pathlib import Path

O = Path(sys.argv[1])
ARM_ORDER = ["m", "main", "ha", "head", "hfx"]
PROFILE_ORDER = ["baseline", "json", "a500", "a2000", "a4000", "a8000", "a16000"]
env = dict(l.split("=", 1) for l in (O / "placement.env").read_text().split())
SERVER = {int(x) for x in env["SERVER"].split(",")}
CLIENT = {int(x) for x in env["CLIENT"].split(",")}


def kv(path):
    return {l.split()[0]: int(l.split()[1]) for l in path.read_text().splitlines() if len(l.split()) == 2}


def busy(stat0, stat1, which):
    def rows(p):
        out = {}
        for l in p.read_text().splitlines():
            m = re.match(r"cpu(\d+) (.*)", l)
            if m:
                v = list(map(int, m[2].split()))
                out[int(m[1])] = (sum(v), v[3] + v[4])
        return out

    a, b = rows(stat0), rows(stat1)
    tot = sum(b[c][0] - a[c][0] for c in which)
    idle = sum(b[c][1] - a[c][1] for c in which)
    return 100.0 * (tot - idle) / tot if tot else 0.0


def percpu(path):
    """/proc/interrupts or /proc/softirqs: {row name: [count per CPU]}"""
    lines = path.read_text().splitlines()
    n = len(lines[0].split())
    out = {}
    for l in lines[1:]:
        f = l.split()
        if not f or not f[0].endswith(":"):
            continue
        vals = []
        for x in f[1:1 + n]:
            if not x.isdigit():
                break
            vals.append(int(x))
        if len(vals) == n:
            out[f[0][:-1]] = vals
    return out


def irq_delta(p0, p1, which):
    if not (p0.is_file() and p1.is_file()):
        return {}
    a, b = percpu(p0), percpu(p1)
    return {k: sum(b[k][c] - a[k][c] for c in which) for k in b if k in a}


def ms(v):
    m = re.match(r"([\d.]+)(us|ms|s)$", v)
    if not m:
        return None
    return float(m[1]) * {"us": 0.001, "ms": 1.0, "s": 1000.0}[m[2]]


def gcan(path):
    t = path.read_text(errors="replace")
    ok = re.search(r"2xx=(\d+)", t)
    dur = re.search(r"requests in ([\d.]+)s", t)
    other = sum(int(x) for x in re.findall(r"[345]xx=(\d+)", t))
    lat = re.search(r"^\s+Latency\s+(\S+)\s+(\S+)\s+(\S+)\s+(\S+)\s+(\S+)", t, re.M)
    check = re.search(r"^JSONCHECK (.*)$", t, re.M)
    return dict(ok=int(ok[1]) if ok else 0, dur=float(dur[1]) if dur else 0.0, non2xx=other,
                mean_ms=ms(lat[1]) if lat else None, p50_ms=ms(lat[2]) if lat else None, p90_ms=ms(lat[3]) if lat else None,
                p99_ms=ms(lat[4]) if lat else None, p999_ms=ms(lat[5]) if lat else None,
                check=json.loads(check[1]) if check else None)


def threads(path):
    out = {}
    for l in path.read_text().splitlines():
        f = l.split()
        if len(f) == 4 and f[2].isdigit() and f[3].isdigit():
            out[f[0]] = (f[1], int(f[2]), int(f[3]))
    return out


runs = []
for gc in sorted((O / "runs").glob("*.gc")):
    label = gc.stem
    m = re.match(r"r(\d+)-(\w+?)-(\w+)$", label)
    if not m or not (O / "runs" / f"{label}.thr1").is_file():
        continue
    r, arm, prof = int(m[1]), m[2], m[3]
    g = gcan(gc)
    base = O / "runs" / label
    c0, c1 = kv(Path(f"{base}.cpu0")), kv(Path(f"{base}.cpu1"))
    wall = float(Path(f"{base}.t1").read_text()) - float(Path(f"{base}.t0").read_text())
    use = c1["usage_usec"] - c0["usage_usec"]
    t0, t1 = threads(Path(f"{base}.thr0")), threads(Path(f"{base}.thr1"))
    workers = [tid for tid in t1 if t1[tid][0].startswith("corten-core-") and tid in t0]
    vol = sum(t1[t][1] - t0[t][1] for t in workers)
    invol = sum(t1[t][2] - t0[t][2] for t in workers)
    ok = g["ok"]
    irq = irq_delta(Path(f"{base}.irq0"), Path(f"{base}.irq1"), SERVER)
    sirq = irq_delta(Path(f"{base}.sirq0"), Path(f"{base}.sirq1"), SERVER)
    cirq = irq_delta(Path(f"{base}.irq0"), Path(f"{base}.irq1"), CLIENT)
    per = lambda d, k: d[k] / ok if ok and k in d else None
    runs.append(dict(round=r, arm=arm, profile=prof, ok=ok, duration=g["dur"], rps=ok / g["dur"] if g["dur"] else 0,
                     non2xx=g["non2xx"], mean_ms=g["mean_ms"], p50_ms=g["p50_ms"], p90_ms=g["p90_ms"], p99_ms=g["p99_ms"], p999_ms=g["p999_ms"],
                     cpu_us=use / ok if ok else None, cpus_busy=use / 1e6 / wall if wall else None,
                     user_us=(c1["user_usec"] - c0["user_usec"]) / ok if ok else None,
                     sys_us=(c1["system_usec"] - c0["system_usec"]) / ok if ok else None,
                     server_busy=busy(Path(f"{base}.stat0"), Path(f"{base}.stat1"), SERVER),
                     client_busy=busy(Path(f"{base}.stat0"), Path(f"{base}.stat1"), CLIENT),
                     workers=len(workers), wakes_per_worker_s=vol / len(workers) / wall if workers and wall else None,
                     wakes_per_req=vol / ok if ok else None, invol_per_worker_s=invol / len(workers) / wall if workers and wall else None,
                     loc_per_req=per(irq, "LOC"), res_per_req=per(irq, "RES"), cal_per_req=per(irq, "CAL"),
                     loc_per_cpu_s=irq["LOC"] / len(SERVER) / wall if "LOC" in irq and wall else None,
                     client_res_per_req=per(cirq, "RES"), client_loc_per_req=per(cirq, "LOC"),
                     sirq_timer_per_req=per(sirq, "TIMER"), sirq_hrtimer_per_req=per(sirq, "HRTIMER"),
                     sirq_netrx_per_req=per(sirq, "NET_RX"), sirq_sched_per_req=per(sirq, "SCHED"),
                     json_check=g["check"]))

ARMS = [a for a in ARM_ORDER if any(x["arm"] == a for x in runs)] + sorted({x["arm"] for x in runs} - set(ARM_ORDER))
PROFILES = [p for p in PROFILE_ORDER if any(x["profile"] == p for x in runs)]
PAIRS = [(a, b) for b in ("m", "main", "ha", "head") for a in ARMS if a != b and b in ARMS and ARMS.index(a) > ARMS.index(b)]


def agg(vals):
    vals = [v for v in vals if v is not None]
    if not vals:
        return None
    mean = st.fmean(vals)
    sd = st.stdev(vals) if len(vals) > 1 else 0.0
    return dict(mean=mean, median=st.median(vals), min=min(vals), max=max(vals), n=len(vals), sd=sd,
                cv_pct=100.0 * sd / mean if mean else 0.0)


T95 = {1: 12.71, 2: 4.30, 3: 3.18, 4: 2.78, 5: 2.57, 6: 2.45, 7: 2.36, 8: 2.31, 9: 2.26, 10: 2.23, 11: 2.20, 12: 2.18, 13: 2.16, 14: 2.14}


def paired(num, den, p, key):
    per = []
    for r in sorted({x["round"] for x in runs}):
        a = [x[key] for x in runs if x["round"] == r and x["profile"] == p and x["arm"] == num]
        b = [x[key] for x in runs if x["round"] == r and x["profile"] == p and x["arm"] == den]
        if a and b and a[0] and b[0]:
            per.append(math.log(a[0] / b[0]))
    if not per:
        return None
    mean = st.fmean(per)
    half = T95.get(len(per) - 1, 2.0) * st.stdev(per) / math.sqrt(len(per)) if len(per) > 1 else float("nan")
    return dict(ratio=math.exp(mean), lo=math.exp(mean - half), hi=math.exp(mean + half), n=len(per),
                min=math.exp(min(per)), max=math.exp(max(per)))


METRICS = ["rps", "mean_ms", "p50_ms", "p90_ms", "p99_ms", "p999_ms", "cpus_busy", "server_busy", "client_busy", "cpu_us", "user_us", "sys_us",
           "wakes_per_worker_s", "wakes_per_req", "loc_per_req", "res_per_req", "cal_per_req", "loc_per_cpu_s", "client_res_per_req",
           "sirq_timer_per_req", "sirq_hrtimer_per_req", "sirq_netrx_per_req", "sirq_sched_per_req"]
table = {}
print("== Per arm and profile (measured): mean over rounds, CV% in brackets")
print(f"{'profile':9} {'arm':5} {'n':>2} {'rps':>16} {'mean ms':>8} {'p50':>7} {'p90':>7} {'p99 ms':>8} {'CPUs busy':>9} {'srv%':>6} {'gen%':>6} "
      f"{'CPU us/req':>14} {'user':>6} {'sys':>6} {'wakes/s/wkr':>12} {'LOC/s/cpu':>10} {'LOC/req':>8} {'RES/req':>8} {'CAL/req':>8} non2xx")
for p in PROFILES:
    for a in ARMS:
        rs = [x for x in runs if x["profile"] == p and x["arm"] == a]
        if not rs:
            continue
        s = {k: agg([x[k] for x in rs]) for k in METRICS}
        table[f"{p} {a}"] = s
        checks = [x["json_check"] for x in rs if x["json_check"]]
        jtxt = f" checked {sum(c.get('checked', 0) for c in checks)} wrong {sum(c.get('wrong', 0) for c in checks)}" if p == "json" else ""
        f = lambda k, w, d: f"{s[k]['mean']:>{w}.{d}f}" if s[k] else f"{'-':>{w}}"
        print(f"{p:9} {a:5} {len(rs):>2} {s['rps']['mean']:>9.0f} [{s['rps']['cv_pct']:.1f}%] {f('mean_ms', 8, 3)} {f('p50_ms', 7, 2)} {f('p90_ms', 7, 2)} {f('p99_ms', 8, 3)} "
              f"{f('cpus_busy', 9, 2)} {f('server_busy', 6, 1)} {f('client_busy', 6, 1)} {s['cpu_us']['mean']:>8.2f} [{s['cpu_us']['cv_pct']:.1f}%] "
              f"{f('user_us', 6, 2)} {f('sys_us', 6, 2)} {f('wakes_per_worker_s', 12, 0)} {f('loc_per_cpu_s', 10, 0)} {f('loc_per_req', 8, 4)} {f('res_per_req', 8, 4)} {f('cal_per_req', 8, 4)} "
              f"{sum(x['non2xx'] for x in rs):>6}{jtxt}")

print("\n== Paired ratios (measured): geometric mean of per-round ratios [95% interval] (min-max)")
ratios = {}
for p in PROFILES:
    for num, den in PAIRS:
        line = []
        pr = None
        for key in ("rps", "mean_ms", "p90_ms", "p99_ms", "cpu_us", "user_us", "sys_us", "cpus_busy", "loc_per_req"):
            pr = paired(num, den, p, key)
            if pr:
                ratios[f"{p} {num}/{den} {key}"] = pr
                line.append(f"{key} {pr['ratio']:.3f} [{pr['lo']:.3f}-{pr['hi']:.3f}] ({pr['min']:.3f}-{pr['max']:.3f})")
        if line:
            n = ratios[f"{p} {num}/{den} rps"]["n"] if f"{p} {num}/{den} rps" in ratios else 0
            print(f"{p:9} {num}/{den} n={n}: " + "; ".join(line))

(O / "summary.json").write_text(json.dumps(dict(runs=runs, table=table, ratios=ratios), indent=1))
