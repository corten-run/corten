#!/usr/bin/env python3
"""Flat instruction profiles from count.sh, as user instructions a request by symbol.

Usage: prof.py <count dir> <arm>-c<conns> [<other arm>-c<conns>] [top]
With one profile: its top symbols. With two: the largest differences (first minus second).
"""
import re
import sys

PERIOD = 200003


def load(base):
    # The profile's shares, scaled to the counted instructions a request of the same run: perf
    # drops samples under load, so the samples alone come up short, and by a different part per arm.
    ok = int(re.search(r"2xx=(\d+)", open(base + ".gc").read()).group(1))
    ins = next(int(line.split(",")[0]) for line in open(base + ".stat") if "instructions" in line)
    out = {}
    for line in open(base + ".flat"):
        parts = line.split(None, 4)
        if len(parts) < 5 or not parts[0].endswith("%"):
            continue
        samples, dso, sym = int(parts[1]), parts[2], parts[4].strip()
        sym = re.sub(r"\s+-\s+-\s*$", "", sym)
        sym = re.sub(r"::h[0-9a-f]{16}$", "", sym)
        if dso != "server":
            sym = "[" + dso + "] " + (sym if dso == "[vdso]" and False else "")
        out[sym] = out.get(sym, 0) + samples
    total = sum(out.values())
    return {sym: v / total * ins / ok for sym, v in out.items()}


def short(sym, width=110):
    return sym if len(sym) <= width else sym[: width - 3] + "..."


def main():
    d, a = sys.argv[1], sys.argv[2]
    rest = sys.argv[3:]
    b = rest[0] if rest and not rest[0].isdigit() else None
    top = int(rest[-1]) if rest and rest[-1].isdigit() else 40
    pa = load(f"{d}/{a}")
    if b is None:
        print(f"{a}: {sum(pa.values()):.0f} instructions:u a request in the profile")
        for sym, v in sorted(pa.items(), key=lambda kv: -kv[1])[:top]:
            print(f"{v:9.1f}  {short(sym)}")
        return
    pb = load(f"{d}/{b}")
    print(f"{a}: {sum(pa.values()):.0f}   {b}: {sum(pb.values()):.0f}   difference {sum(pa.values()) - sum(pb.values()):+.0f}")
    diff = {s: pa.get(s, 0) - pb.get(s, 0) for s in set(pa) | set(pb)}
    rows = sorted(diff.items(), key=lambda kv: -abs(kv[1]))[:top]
    for sym, v in sorted(rows, key=lambda kv: -kv[1]):
        print(f"{v:+9.1f}  {pa.get(sym, 0):8.1f} {pb.get(sym, 0):8.1f}  {short(sym)}")


main()
