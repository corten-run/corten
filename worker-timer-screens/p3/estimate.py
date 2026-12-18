"""Estimate the composite with the measured P-safe/M and P3/M ratios applied to Corten's current arena rows.
python -I estimate.py <summary.json>
Scales rps (and the latencies) of async, baseline, limited-conn and json in arena-repin2's
live-after/corten-results.json by the paired ratios, then ranks each with arena-repin2's rank-after.py
against the live board (arena-repin2/live/live-data.json). Estimated, not measured on the arena."""
import copy, json, re, subprocess, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPIN = HERE.parent / "arena-repin2"
LIVE = REPIN / "live" / "live-data.json"
ROWS = REPIN / "live-after" / "corten-results.json"
S = json.load(open(sys.argv[1], encoding="utf-8"))
MAP = {"async-32000": "async", "baseline-4096": "baseline", "limited-conn-4096": "limited", "json-4096": "json"}


def scale_lat(text, ratio):
    m = re.match(r"([\d.]+)(us|ms|s)$", text or "")
    return f"{float(m[1]) * ratio:.2f}{m[2]}" if m else text


base = json.load(open(ROWS, encoding="utf-8"))
outs = {"current": ROWS}
CAP = float(sys.argv[2]) if len(sys.argv) > 2 else None  # optional async rps ratio cap (CPU-bound arena host)
for arm in ("psafe", "p3") + (("psafe-capped", "p3-capped") if CAP else ()):
    rows = copy.deepcopy(base)
    src = arm.split("-")[0]
    print(f"== {arm.upper()}/M ratios applied (measured on the c-8, paired geometric means)")
    for key, prof in MAP.items():
        r = S["ratios"].get(f"{prof} {src}/m rps")
        if r and arm.endswith("capped") and prof == "async":
            r = dict(r, ratio=min(r["ratio"], CAP))
        if not r:
            print(f"  {key}: no ratio; left as is"); continue
        row = rows["results"][key]
        old = row["rps"]; row["rps"] = round(old * r["ratio"])
        for lk, mk in (("avg_latency", "mean_ms"), ("p99_latency", "p99_ms")):
            lr = S["ratios"].get(f"{prof} {src}/m {mk}")
            if lr:
                row[lk] = scale_lat(row.get(lk), lr["ratio"])
        print(f"  {key}: rps {old:,} -> {row['rps']:,} (x{r['ratio']:.4f} [{r['lo']:.4f}-{r['hi']:.4f}])")
    path = HERE / f"corten-results-{arm}.json"
    path.write_text(json.dumps(rows, indent=1))
    outs[arm] = path
for label, path in outs.items():
    print(f"\n== rank-after.py with {label} rows ({path.name})")
    res = subprocess.run([sys.executable, "-I", str(REPIN / "rank-after.py"), str(LIVE), str(path)], capture_output=True, text=True)
    print(res.stdout.strip()); print(res.stderr.strip()) if res.returncode else None
