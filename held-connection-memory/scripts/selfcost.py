"""selfcost.py <profiles directory> <requests a window>: each build's self cost by function in the
close case's counted dumps (every thread, both windows), per connection, and the differences
prev - base, head - base and head - prev, from the callgrind_annotate files profiles.sh wrote.
Function names only: the file and object columns are left out (the object names the build), and
generic arguments below the outermost are written `…`, since the connection task's type is named
differently in each build. Entries equal to the dump's program total (the frames callgrind_annotate
reports at the whole cost) are left out."""
import collections, glob, os, re, sys

directory, requests = sys.argv[1], int(sys.argv[2])
line = re.compile(r"^\s*([\d,]+)\s+(\S+?):(.*?)(?: \[[^\]]*\])?$")

def short(name):
    out, depth = [], 0
    for ch in name:
        if ch == "<":
            depth += 1
            if depth == 2:
                out.append("<…")
                continue
        elif ch == ">":
            depth -= 1
            if depth == 1:
                out.append(">")
                continue
        if depth < 2:
            out.append(ch)
    return "".join(out)

def costs(build):
    runs = sorted(glob.glob(os.path.join(directory, build, "run-*")))
    total = collections.Counter()
    for run in runs:
        for path in sorted(glob.glob(os.path.join(run, "callgrind.2-*.annotate"))):
            text = open(path, encoding="utf-8", errors="replace").read()
            whole = int(re.search(r"([\d,]+)\s+PROGRAM TOTALS", text).group(1).replace(",", ""))
            for row in text.split("file:function", 1)[1].splitlines()[2:]:
                m = line.match(row)
                if m and int(m.group(1).replace(",", "")) != whole:
                    total[short(m.group(3))] += int(m.group(1).replace(",", ""))
    return {name: value / (len(runs) * requests) for name, value in total.items()}, len(runs)

builds = {}
for build in ("base", "prev", "head"):
    builds[build], windows = costs(build)
    with open(os.path.join(directory, f"selfcost-{build}.tsv"), "w", encoding="utf-8", newline="\n") as out:
        out.write("instructions a connection\tfunction\n")
        for name, value in sorted(builds[build].items(), key=lambda item: -item[1]):
            out.write(f"{value:.3f}\t{name}\n")
for a, b in (("base", "prev"), ("base", "head"), ("prev", "head")):
    names = set(builds[a]) | set(builds[b])
    rows = sorted(((builds[b].get(n, 0) - builds[a].get(n, 0), n) for n in names), key=lambda row: -abs(row[0]))
    with open(os.path.join(directory, f"selfcost-diff-{b}-less-{a}.tsv"), "w", encoding="utf-8", newline="\n") as out:
        out.write(f"{b} less {a}, instructions a connection (threshold 100 instructions a dump)\tfunction\n")
        out.write(f"{sum(builds[b].values()) - sum(builds[a].values()):+.3f}\tall functions over the threshold\n")
        for diff, name in rows:
            if abs(diff) >= 0.5:
                out.write(f"{diff:+.3f}\t{name}\n")
print("done")
