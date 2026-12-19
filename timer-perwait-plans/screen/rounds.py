import json,sys
s=json.load(open(sys.argv[1]))
for p in ("a2000","a4000","a8000","a16000"):
    print(p)
    for a in ("m","main","ha","head","hfx"):
        rs=sorted([x for x in s["runs"] if x["profile"]==p and x["arm"]==a], key=lambda x:x["round"])
        print("  %-5s"%a, "  ".join("r%d %6.0f p99 %5.1f cpu %5.2f busy %4.2f"%(x["round"],x["rps"],x["p99_ms"] or 0,x["cpu_us"],x["cpus_busy"]) for x in rs))
