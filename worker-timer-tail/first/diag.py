"""Read the diagnostic pass (out/diag/d<r>-<arm>-<step>.json and .gc): per arm and step, the entry's
lateness of the /delay wait's resume (deadline to handler resumed: timer lateness plus run-queue
wait), Corten's lateness at fire by path, waits per fire, busy stretches between parks, and counts.
Usage: python diag.py <out dir>. Prints tables (measured)."""
import json
import re
import sys
from pathlib import Path

O = Path(sys.argv[1]) / "diag"
ARMS = ["mx", "p3x", "pax", "pdx"]
STEPS = ["a500", "a2000", "a4000", "a8000", "a16000"]
COUNTS = ["queued", "tokio", "parks", "unparks", "backstop", "ring", "sets", "-"]


def upper(i):  # bucket i's upper edge in ms
    if i < 100:
        return (i + 1) * 0.02
    if i < 190:
        return 2 + (i - 99) * 0.2
    if i < 280:
        return 20 + (i - 189) * 2
    return float("inf")


def mid(i):
    lo = 0 if i == 0 else upper(i - 1)
    hi = upper(i)
    return lo if hi == float("inf") else (lo + hi) / 2


def add(a, b):
    return [x + y for x, y in zip(a, b)] if a else list(b)


def pct(h, q):
    n = sum(h)
    if not n:
        return None
    k, s = q * n, 0
    for i, v in enumerate(h):
        s += v
        if s >= k:
            return upper(i)
    return float("inf")


def mean(h):
    n = sum(h)
    return sum(mid(i) * v for i, v in enumerate(h)) / n if n else None


def fmt(v, w=6, d=2):
    return f"{'-':>{w}}" if v is None else f"{v:>{w}.{d}f}"


data = {}
for f in sorted(O.glob("d*.json")):
    m = re.match(r"d(\d+)-(\w+?)-(a\d+)$", f.stem)
    if not m:
        continue
    try:
        j = json.loads(f.read_text())
    except ValueError:
        print("unreadable", f.name)
        continue
    gc = (O / f"{f.stem}.gc").read_text(errors="replace")
    ok = int(re.search(r"2xx=(\d+)", gc)[1]) if re.search(r"2xx=(\d+)", gc) else 0
    lat = re.search(r"^\s+Latency\s+(\S+)\s+(\S+)\s+(\S+)\s+(\S+)\s+(\S+)", gc, re.M)
    d = data.setdefault((m[2], m[3]), dict(entry=[], late={}, batch={}, busy=[], counts=[0] * 8, ok=0, runs=0, gc=[]))
    d["runs"] += 1
    d["ok"] += ok
    d["gc"].append(lat.groups() if lat else None)
    for row in j["entry"]:
        d["entry"] = add(d["entry"], row)
    for t in j["corten"] or []:
        for p, h in t["late"].items():
            d["late"][p] = add(d["late"].get(p), h)
        for p, h in t["batch"].items():
            d["batch"][p] = add(d["batch"].get(p), h)
        d["busy"] = add(d["busy"], t["busy"])
        d["counts"] = [a + b for a, b in zip(d["counts"], t["counts"])]

print("== Resume lateness of the /delay wait, deadline to handler resumed (ms; measured, histogram bucket upper edges)")
print(f"{'step':7} {'arm':4} {'runs':>4} {'waits':>9} {'mean':>6} {'p50':>6} {'p90':>6} {'p99':>6} {'p99.9':>6}   gcannon avg/p50/p90/p99/p99.9")
for s in STEPS:
    for a in ARMS:
        d = data.get((a, s))
        if not d:
            continue
        h = d["entry"]
        print(f"{s:7} {a:4} {d['runs']:>4} {sum(h):>9} {fmt(mean(h))} {fmt(pct(h, .5))} {fmt(pct(h, .9))} {fmt(pct(h, .99))} {fmt(pct(h, .999))}   "
              + " | ".join("/".join(g) for g in d["gc"] if g))

print("\n== Corten's queue: waits ended by path, lateness at fire (ms), waits per fire (measured)")
for s in STEPS:
    for a in ARMS[1:]:
        d = data.get((a, s))
        if not d:
            continue
        tot = sum(sum(h) for h in d["late"].values())
        parts = []
        for p in ("park", "unpark", "backstop", "ring"):
            h = d["late"].get(p) or []
            n = sum(h)
            if not n:
                continue
            b = d["batch"].get(p) or []
            fires = sum(b)
            parts.append(f"{p} {100 * n / tot:.1f}% late mean {fmt(mean(h), 0, 3)} p99 {fmt(pct(h, .99), 0, 2)}; {fires} fires, {n / fires:.1f} a fire")
        print(f"{s:7} {a:4} ended {tot}: " + "; ".join(parts))
        c = d["counts"]
        sec = 10.0 * d["runs"] * 4  # worker-seconds: 10 s runs, 4 workers (approximate: includes no warm-up)
        busy = d["busy"]
        print(f"{'':12} counts/req: " + ", ".join(f"{COUNTS[i]} {c[i] / d['ok']:.4f}" for i in range(7) if d["ok"])
              + f"; busy stretch before a park (ms) p50 {fmt(pct(busy, .5), 0, 2)} p90 {fmt(pct(busy, .9), 0, 2)} p99 {fmt(pct(busy, .99), 0, 2)}"
              + f"; parks/s/worker {c[2] / sec:.0f}")
