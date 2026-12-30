# live-delivery

Measured commit: `60b9ea013ff8eb736268950fcb4b6776ce5aeced`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-30T05:03:08Z

Runner exit: 0

5 passes, each with a fresh container per app and a different app first. The app has one CPU and 1 GiB. 10 messages/s go to every client for 20 s. Figures are median [min–max] over the passes. One app is ahead of another only when their ranges do not overlap. A range covers one run on one host, so compare runs only on the same CPU model.

Delay is from when a message is published, or was due if the app held up the one before it, until a client has it. CPU is the whole container's, as a share of its one core. Missed, repeated, dropped and failed publishes are totals over the passes: messages a client never got, messages it got twice (not counted as delivered), connections that closed, and publishes the app did not accept. (4/5) means one pass of five failed or never got there. When the busiest load thread nears 100%, the load generator may be the limit, not the app.

### 1,000 clients

10,000 deliveries/s offered.

| Adapter | Delivered/s | Delay p50 ms | Delay p99 ms | CPU % | CPU µs per delivery | Memory MiB | Missed | Repeated | Dropped | Failed publishes | Busiest load thread % |
|---|---|---|---|---|---|---|---|---|---|---|---|
| corten | 9998 [9998–9999] | 8.5 [8.3–9.4] | 18.2 [18.1–18.5] | 16 [15–17] | 15.73 [15.40–17.45] | 10 [10–10] | 0 | 0 | 0 | 0 | 6 [6–7] |
| aspnet | 9998 [9998–9999] | 14.4 [13.6–18.3] | 32.5 [31.8–37.8] | 28 [26–32] | 28.19 [26.35–32.18] | 76 [75–76] | 0 | 0 | 0 | 0 | 6 [5–6] |
| phoenix | 9998 [9997–9999] | 13.1 [11.7–13.8] | 31.6 [29.7–32.0] | 27 [24–28] | 26.75 [24.50–28.43] | 225 [224–226] | 0 | 0 | 0 | 0 | 6 [6–7] |
| gin | 9998 [9998–9999] | 11.9 [11.3–12.2] | 24.5 [24.4–24.6] | 22 [20–22] | 21.53 [20.15–22.00] | 49 [49–51] | 0 | 0 | 0 | 0 | 6 [6–6] |
| drogon | 9998 [9998–9998] | 7.2 [6.9–7.6] | 17.0 [16.7–17.3] | 14 [13–14] | 13.72 [12.96–14.48] | 12 [12–13] | 0 | 0 | 0 | 0 | 6 [6–6] |
| leptos | 9998 [9998–9999] | 9.9 [9.3–10.7] | 20.7 [20.7–21.1] | 18 [17–20] | 18.47 [17.27–19.66] | 20 [20–20] | 0 | 0 | 0 | 0 | 6 [6–6] |

### 10,000 clients

100,000 deliveries/s offered.

| Adapter | Delivered/s | Delay p50 ms | Delay p99 ms | CPU % | CPU µs per delivery | Memory MiB | Missed | Repeated | Dropped | Failed publishes | Busiest load thread % |
|---|---|---|---|---|---|---|---|---|---|---|---|
| corten | 99843 [99705–99932] | 94.2 [91.6–113.9] | 241.9 [237.1–247.3] | 100 [100–100] | 10.01 [10.00–10.03] | 91 [91–91] | 0 | 0 | 0 | 0 | 29 [22–32] |
| aspnet | 49068 [46651–49618] | 5848.3 [4709.1–5956.9] | 10333.8 [10152.9–10803.8] | 100 [100–100] | 20.37 [20.14–21.42] | 289 [289–290] | 0 | 0 | 0 | 0 | 16 [15–16] |
| phoenix | 33385 [29679–33971] | 6466.2 [6260.8–7015.2] | 13251.8 [13107.6–14136.5] | 100 [100–100] | 29.91 [29.40–33.64] | 683 [677–689] | 0 | 0 | 0 | 0 | 13 [12–13] |
| gin | 99248 [72023–100370] | 300.1 [252.2–2863.4] | 855.1 [535.7–5925.2] | 100 [100–100] | 10.07 [9.96–13.88] | 467 [465–472] | 0 | 0 | 0 | 0 | 16 [16–18] |
| drogon | 69276 [48848–79025] | 2906.2 [1507.7–6134.8] | 6106.3 [4151.1–10236.7] | 100 [100–100] | 14.37 [12.59–20.40] | 99 [99–99] | 0 | 0 | 0 | 0 | 43 [21–50] |
| leptos | 99930 [99277–99937] | 117.7 [113.4–121.7] | 290.4 [270.8–313.6] | 100 [100–100] | 10.00 [10.00–10.07] | 191 [191–191] | 0 | 0 | 0 | 0 | 19 [19–20] |

### Memory per connection

The growth from 1,000 to 10,000 clients, divided by the clients added.

| Adapter | KiB per connection |
|---|---|
| corten | 9.2 [9.2–9.2] |
| aspnet | 24.3 [24.3–24.4] |
| phoenix | 52.0 [51.4–52.7] |
| gin | 47.5 [47.1–48.2] |
| drogon | 9.8 [9.8–9.8] |
| leptos | 19.5 [19.5–19.5] |

### Every client reconnects at once

All 10,000 connections close together while messages continue, as when a deploy replaces the server. The process itself does not restart. A client is back when it has a message published after it went. Missed counts the messages each client never got: a plain stream has no way to ask for them, and Corten's feed resumes from where it stopped. An app that could not keep up with this many clients above starts this test already behind, so its time includes catching up.

| Adapter | Clients back | Half back ms | All back ms | Missed per client |
|---|---|---|---|---|
| corten | 10000 [10000–10000] | 1117 [1060–1243] | 2050 [1934–2154] | 0.0 [0.0–0.0] |
| aspnet | 10000 [10000–10000] | 4434 [3435–4854] | 5391 [5081–5987] | 5.9 [2.2–7.0] |
| phoenix | 10000 [10000–10000] | 15307 [13460–23444] | 31619 [23990–36276] | 40.9 [21.5–145.0] |
| gin | 10000 [10000–10000] | 1998 [1763–2123] | 3264 [2511–3605] | 13.9 [7.4–17.5] |
| drogon | 10000 [10000–10000] | 2090 [2072–2589] | 25335 [19191–36894] | 50.9 [39.8–61.8] |
| leptos | 10000 [10000–10000] | 1314 [1207–1367] | 2313 [2146–2384] | 13.4 [12.0–13.9] |
