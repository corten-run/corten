"""Read the perf stat pass (out/stat/s<n>-<arm>-<step>.stat and its snapshots): per step, each event's
count a request for every arm, with the arm's rate and CPU. A window's requests are its count of sendto calls (one an answer); without that event, the
window's cgroup CPU time over the whole run's CPU time a request. Usage: python statsum.py <out dir> [stat|hw]. Prints tables (measured; requests in the
window estimated as said) and writes <out>/statsum.json (hwsum.json)."""
import json
import re
import sys
from collections import defaultdict
from pathlib import Path

O = Path(sys.argv[1])
SUB = sys.argv[2] if len(sys.argv) > 2 else "stat"  # "hw" for the screen run's hardware-counter pass
S = O / SUB
ARM_ORDER = ["m", "main", "ha", "head", "hfx"]
PAIRS = [("main", "m"), ("ha", "m"), ("ha", "main"), ("head", "m"), ("head", "main"), ("head", "ha"), ("hfx", "m"), ("hfx", "main"), ("hfx", "head")]


def kv(path):
    return {l.split()[0]: int(l.split()[1]) for l in path.read_text().splitlines() if len(l.split()) == 2}


def percpu(path):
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


env = dict(l.split("=", 1) for l in (O / "placement.env").read_text().split())
SERVER = [int(x) for x in env["SERVER"].split(",")]
data = defaultdict(lambda: defaultdict(list))  # step -> arm -> [run dict]
for stat in sorted(S.glob("[sh]*.stat")):
    m = re.match(r"[sh](\d+)-(\w+?)-(a\d+)$", stat.stem)
    if not m:
        continue
    base = S / stat.stem
    gc = Path(f"{base}.gc").read_text(errors="replace")
    ok = int(re.search(r"2xx=(\d+)", gc)[1]) if re.search(r"2xx=(\d+)", gc) else 0
    dur = float(re.search(r"requests in ([\d.]+)s", gc)[1]) if re.search(r"requests in ([\d.]+)s", gc) else 0.0
    if not ok:
        continue
    c0, c1 = kv(Path(f"{base}.cpu0")), kv(Path(f"{base}.cpu1"))
    w0, w1 = kv(Path(f"{base}.wcpu0")), kv(Path(f"{base}.wcpu1"))
    cpu_us = (c1["usage_usec"] - c0["usage_usec"]) / ok
    wuse = w1["usage_usec"] - w0["usage_usec"]
    wall = float(Path(f"{base}.wt1").read_text()) - float(Path(f"{base}.wt0").read_text())
    reqs = wuse / cpu_us
    ev = {}
    for line in stat.read_text().splitlines():
        f = line.split(",")
        if len(f) < 4 or line.startswith("#"):
            continue
        try:
            ev[f[2]] = float(f[0])
        except ValueError:
            ev[f[2]] = None
    has_irq = Path(f"{base}.wirq0").is_file()
    i0, i1 = (percpu(Path(f"{base}.wirq0")), percpu(Path(f"{base}.wirq1"))) if has_irq else ({}, {})
    for k in ("LOC", "RES", "CAL"):
        if k in i0 and k in i1:
            ev[f"/proc/interrupts {k} (server CPUs, all tasks)"] = float(sum(i1[k][c] - i0[k][c] for c in SERVER))
    if ev.get('syscalls:sys_enter_sendto'):
        reqs = ev['syscalls:sys_enter_sendto']  # one sendto an answer: the window's own request count
    data[m[3]][m[2]].append(dict(ok=ok, rps=ok / dur if dur else 0, cpu_us=cpu_us, sys_us=(c1["system_usec"] - c0["system_usec"]) / ok,
                                 user_us=(c1["user_usec"] - c0["user_usec"]) / ok, window_s=wall, window_cpus=wuse / 1e6 / wall,
                                 window_reqs=reqs, ev=ev))

out = {}
for step in sorted(data, key=lambda s: int(s[1:])):
    arms = [a for a in ARM_ORDER if a in data[step]] + sorted(set(data[step]) - set(ARM_ORDER))
    pairs = [(x, y) for x, y in PAIRS if x in arms and y in arms]
    print(f"\n== {step}: counts a request (measured counts over the window's sendto calls), mean of the passes")
    print(f"{'':52}" + "".join(f"{a:>11}" for a in arms) + "".join(f"{x + '-' + y:>10}" for x, y in pairs))
    mean = lambda arm, f: sum(f(r) for r in data[step][arm]) / len(data[step][arm])
    for key, f, d in (("passes", lambda r: 1.0, 0), ("rps (whole 12 s run)", lambda r: r["rps"], 0), ("CPU us/req (whole run)", lambda r: r["cpu_us"], 2),
                      ("  user us/req", lambda r: r["user_us"], 2), ("  system us/req", lambda r: r["sys_us"], 2),
                      ("CPUs busy in the window", lambda r: r["window_cpus"], 3)):
        if key == "passes":
            print(f"{key:52}" + "".join(f"{len(data[step][a]):>11}" for a in arms))
            continue
        print(f"{key:52}" + "".join(f"{mean(a, f):>11.{d}f}" for a in arms))
    events = []
    for a in arms:
        for r in data[step][a]:
            for e in r["ev"]:
                if e not in events:
                    events.append(e)
    rows = {}
    for e in events:
        vals = {}
        for a in arms:
            xs = [r["ev"][e] / r["window_reqs"] for r in data[step][a] if r["ev"].get(e) is not None]
            vals[a] = sum(xs) / len(xs) if xs else None
        rows[e] = vals
        scale, unit = (1.0, "")
        if e == "task-clock":
            scale, unit = 1000.0, " (us)"  # msec -> usec
        cell = lambda v: f"{'-':>11}" if v is None else (f"{v * scale:>11.1f}" if abs(v * scale) >= 100 else f"{v * scale:>11.4f}")
        diff = lambda x, y: f"{'-':>10}" if vals.get(x) is None or vals.get(y) is None else (
            f"{(vals[x] - vals[y]) * scale:>+10.1f}" if abs(vals[x] * scale) >= 100 else f"{(vals[x] - vals[y]) * scale:>+10.4f}")
        print(f"{(e + unit)[:51]:52}" + "".join(cell(vals[a]) for a in arms) + "".join(diff(x, y) for x, y in pairs))
    out[step] = dict(arms={a: data[step][a] for a in arms}, per_request=rows)
    # Derived: cycles and instructions totals, IPC, and CPU time against cycles.
    def tot(a, x):
        u, k = rows.get(f"{x}:u", {}).get(a), rows.get(f"{x}:k", {}).get(a)
        return None if u is None or k is None else u + k
    if any(tot(a, "cycles") for a in arms):
        print(f"{'cycles (u+k)':52}" + "".join(f"{tot(a, 'cycles'):>11.0f}" if tot(a, 'cycles') else f"{'-':>11}" for a in arms))
        print(f"{'instructions (u+k)':52}" + "".join(f"{tot(a, 'instructions'):>11.0f}" if tot(a, 'instructions') else f"{'-':>11}" for a in arms))
        print(f"{'instructions per cycle':52}" + "".join(f"{tot(a, 'instructions') / tot(a, 'cycles'):>11.3f}" if tot(a, 'cycles') else f"{'-':>11}" for a in arms))
        tc = rows.get("task-clock", {})
        print(f"{'cycles per us of task-clock':52}" + "".join(f"{tot(a, 'cycles') / (tc[a] * 1000):>11.1f}" if tot(a, 'cycles') and tc.get(a) else f"{'-':>11}" for a in arms))

(O / f"{SUB}sum.json").write_text(json.dumps(out, indent=1))
