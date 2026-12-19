#!/usr/bin/env python3
"""The timer-perwait gate, read from a screen's summary.json: gate.py <summary.json>.

For each candidate arm (ha, head, hfx) against both mains (m: before #3366; main: with it), the
paired ratios (geometric mean of the rounds' ratios, 95% interval) the brief's gate names:
  keep #3366's gain at a500 and a2000 (rps against main, and against m)
  no worse than m on rps at a4000 and a8000, with p99 not rising
  baseline and json unchanged
A ratio "holds" when its interval reaches the mark (1.0) on the good side: rps upper bound >= 1,
p99 lower bound <= 1. It is "clear" when the point estimate is on the good side as well.
"""
import json
import sys

s = json.load(open(sys.argv[1]))
R = s["ratios"]
ARMS = [a for a in ("ha", "head", "hfx") if any(k.split()[1].startswith(a + "/") for k in R)]
PROFILES = ["baseline", "json", "a500", "a2000", "a4000", "a8000", "a16000"]


def cell(p, num, den, key):
    r = R.get(f"{p} {num}/{den} {key}")
    return f"{r['ratio']:.3f} [{r['lo']:.3f}-{r['hi']:.3f}]" if r else "-"


def get(p, num, den, key):
    return R.get(f"{p} {num}/{den} {key}")


print(f"rounds: {max(x['round'] for x in s['runs'])}; runs: {len(s['runs'])}; non-2xx: {sum(x['non2xx'] for x in s['runs'])}")
for den in ("m", "main"):
    print(f"\n== against {den}: rps | p99 | CPU us/req (paired ratio [95% interval], measured)")
    for p in PROFILES:
        for a in (["main"] if den == "m" else []) + ARMS:
            print(f"{p:9} {a + '/' + den:10} rps {cell(p, a, den, 'rps'):24} p99 {cell(p, a, den, 'p99_ms'):24} cpu {cell(p, a, den, 'cpu_us'):24} mean {cell(p, a, den, 'mean_ms')}")

print("\n== gate")
for a in ARMS:
    fails = []
    notes = []
    for p in ("a500", "a2000"):
        r = get(p, a, "main", "rps")
        if r and r["hi"] < 1.0:
            fails.append(f"{p} rps below main ({r['ratio']:.3f}, upper {r['hi']:.3f})")
        elif r and r["ratio"] < 1.0:
            notes.append(f"{p} rps {r['ratio']:.3f} of main's, interval reaches 1")
    for p in ("a4000", "a8000"):
        r = get(p, a, "m", "rps")
        if r and r["hi"] < 1.0:
            fails.append(f"{p} rps below m ({r['ratio']:.3f}, upper {r['hi']:.3f})")
        elif r and r["ratio"] < 1.0:
            notes.append(f"{p} rps {r['ratio']:.3f} of m's, interval reaches 1")
        r = get(p, a, "m", "p99_ms")
        if r and r["lo"] > 1.0:
            fails.append(f"{p} p99 above m ({r['ratio']:.3f}, lower {r['lo']:.3f})")
        elif r and r["ratio"] > 1.0:
            notes.append(f"{p} p99 {r['ratio']:.3f} of m's, interval reaches 1")
    for p in ("baseline", "json"):
        for den in ("m", "main"):
            r = get(p, a, den, "rps")
            if r and (r["hi"] < 1.0 or r["lo"] > 1.0):
                (fails if r["hi"] < 1.0 else notes).append(f"{p} rps {r['ratio']:.3f} of {den}'s [{r['lo']:.3f}-{r['hi']:.3f}]")
    print(f"{a}: {'FAIL' if fails else 'pass'}" + ("; " + "; ".join(fails) if fails else "") + (" | notes: " + "; ".join(notes) if notes else ""))
