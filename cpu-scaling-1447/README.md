# Corten and nine other servers on 1, 2, 4 and 8 CPUs

Evidence for "From one CPU to eight" in docs/performance.md and the 2026-12-27 entry of design
Choice 79, measured on 2026-12-27 for corten-run/corten#1447.

1. `setup.sh` builds the servers: the HttpArena entries at `3ac680ccf9` unchanged, and Corten's
   entry in `corten/` (Corten 0.7.1, no profile-guided build, `per_core()` when `PER_CORE` is set).
   It also builds the load generator, gcannon, at `a7ab6f907f`.
2. `run.py` checks that every server gives the same JSON data, then measures: `out/results.csv`.
3. `probe.py` measures Corten's runtimes on 1 and 2 CPUs by open connections: `out/probe.csv`.
   `corten2/` is the same entry with the runtime chosen by an environment variable.
4. `warm.py` measures ASP.NET Core and Spring Boot again after a longer warmup: `out/warm.csv`.
5. `node tables.cjs out/results.csv out/warm.csv` prints the two tables. Its other rows come from
   `results.csv`, which has those two servers' first, barely warmed readings too.

`out/host.txt` has the host, versions and image ids. `out/siblings.json` is how much work CPU 8
did while each other CPU was busy, against alone: none halved it, so none clearly shared its core.
