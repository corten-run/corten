#!/usr/bin/env python3
"""Markdown tables of a timer-perwait screen: table.py <summary.json>.

Per profile: each arm's mean requests a second, p99 and CPU a request over the rounds, then the
paired ratios (geometric mean of the rounds' ratios, 95% interval) against both mains.
"""
import json
import sys

s = json.load(open(sys.argv[1]))
R, T = s["ratios"], s["table"]
ARMS = [a for a in ("m", "main", "ha", "head", "hfx") if any(k.endswith(" " + a) for k in T)]
PROFILES = [p for p in ("baseline", "json", "a500", "a2000", "a4000", "a8000", "a16000") if any(k.startswith(p + " ") for k in T)]
NAME = {"baseline": "baseline", "json": "json", "a500": "async 500", "a2000": "async 2,000", "a4000": "async 4,000", "a8000": "async 8,000", "a16000": "async 16,000"}


def r(p, num, den, key):
    x = R.get(f"{p} {num}/{den} {key}")
    return f"{x['ratio']:.3f} ({x['lo']:.3f}..{x['hi']:.3f})" if x else "-"


print("| Profile | " + " | ".join(f"{a} rps" for a in ARMS) + " | " + " | ".join(f"{a} p99 ms" for a in ARMS) + " |")
print("| --- |" + " ---: |" * (2 * len(ARMS)))
for p in PROFILES:
    print(f"| {NAME[p]} | " + " | ".join(f"{T[f'{p} {a}']['rps']['mean']:,.0f}" for a in ARMS) + " | "
          + " | ".join(f"{T[f'{p} {a}']['p99_ms']['mean']:.1f}" for a in ARMS) + " |")

for den in ("m", "main"):
    nums = [a for a in ARMS if a != den and ARMS.index(a) > ARMS.index(den)]
    for key, label in (("rps", "requests a second"), ("p99_ms", "p99"), ("cpu_us", "CPU a request")):
        print(f"\n{label}, of {den}'s:\n")
        print("| Profile | " + " | ".join(nums) + " |")
        print("| --- |" + " --- |" * len(nums))
        for p in PROFILES:
            print(f"| {NAME[p]} | " + " | ".join(r(p, a, den, key) for a in nums) + " |")

n = {}
for x in s["runs"]:
    n[(x["profile"], x["arm"])] = n.get((x["profile"], x["arm"]), 0) + 1
print("\nrounds an arm and profile:", sorted(set(n.values())), "; non-2xx:", sum(x["non2xx"] for x in s["runs"]))
