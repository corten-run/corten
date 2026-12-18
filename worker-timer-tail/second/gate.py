"""Read summary.json from the PDC screen: per-round async values per arm, and the gate's ratios.
Usage: python gate.py <summary.json>"""
import json
import sys

S = json.load(open(sys.argv[1]))
runs, ratios = S["runs"], S["ratios"]
ARMS = ["m", "p3", "pd", "pdc"]
for p in ["a2000", "a4000", "a8000", "a16000"]:
    print(f"== {p}: per round rps / p99 ms / CPU us a request (measured)")
    for r in sorted({x["round"] for x in runs}):
        cells = []
        for a in ARMS:
            x = next((x for x in runs if x["round"] == r and x["profile"] == p and x["arm"] == a), None)
            cells.append(f"{a} {x['rps']:>8.0f} {x['p99_ms']:>6.1f} {x['cpu_us']:>5.2f}" if x else f"{a} -")
        print(f"r{r}: " + " | ".join(cells))
print("\n== Gate ratios (measured, paired geometric mean [95% interval])")
for p in ["baseline", "json", "a500", "a2000", "a4000", "a8000", "a16000"]:
    for pair in ["pdc/m", "pdc/p3", "pdc/pd", "p3/m", "pd/m"]:
        out = []
        for k in ["rps", "p99_ms", "cpu_us"]:
            v = ratios.get(f"{p} {pair} {k}")
            if v:
                out.append(f"{k} {v['ratio']:.3f} [{v['lo']:.3f}-{v['hi']:.3f}]")
        print(f"{p:8} {pair:7} " + "; ".join(out))
