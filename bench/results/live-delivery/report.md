# live-delivery

Measured commit: `c301b6a4fc3d8f31e0a6b67a14cea1082c1939a4`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-23T05:03:15Z

Runner exit: 0

5 passes, each with a fresh container per app and a different app first. The app has one CPU and 1 GiB. 10 messages/s go to every client for 20 s. Figures are median [min–max] over the passes. One app is ahead of another only when their ranges do not overlap. A range covers one run on one host, so compare runs only on the same CPU model.

Delay is from when a message is published, or was due if the app held up the one before it, until a client has it. CPU is the whole container's, as a share of its one core. Missed, repeated, dropped and failed publishes are totals over the passes: messages a client never got, messages it got twice (not counted as delivered), connections that closed, and publishes the app did not accept. (4/5) means one pass of five failed or never got there. When the busiest load thread nears 100%, the load generator may be the limit, not the app.

### 1,000 clients

10,000 deliveries/s offered.

| Adapter | Delivered/s | Delay p50 ms | Delay p99 ms | CPU % | CPU µs per delivery | Memory MiB | Missed | Repeated | Dropped | Failed publishes | Busiest load thread % |
|---|---|---|---|---|---|---|---|---|---|---|---|
| corten | 9998 [9998–9999] | 8.7 [8.6–9.3] | 19.0 [18.8–19.3] | 16 [16–17] | 16.18 [15.77–17.26] | 10 [10–10] | 0 | 0 | 0 | 0 | 6 [6–7] |
| aspnet | 9998 [9998–9999] | 15.9 [14.1–18.9] | 37.2 [37.1–38.0] | 30 [28–32] | 29.75 [27.78–32.15] | 75 [72–76] | 0 | 0 | 0 | 0 | 6 [6–6] |
| phoenix | 9998 [9998–9999] | 13.7 [12.6–14.8] | 32.5 [31.0–33.3] | 28 [26–31] | 28.10 [25.94–31.01] | 226 [225–227] | 0 | 0 | 0 | 0 | 6 [6–7] |
| gin | 9998 [9998–9998] | 11.5 [10.8–12.3] | 24.8 [24.1–25.2] | 21 [19–22] | 20.79 [19.21–22.24] | 51 [50–51] | 0 | 0 | 0 | 0 | 6 [6–7] |
| drogon | 9998 [9998–9999] | 8.1 [7.5–8.7] | 17.4 [17.3–17.5] | 16 [14–17] | 15.60 [14.33–16.50] | 12 [12–12] | 0 | 0 | 0 | 0 | 6 [6–6] |
| leptos | 9998 [9998–9999] | 10.0 [8.8–10.1] | 20.8 [20.3–21.0] | 19 [16–19] | 18.67 [16.29–18.93] | 20 [20–20] | 0 | 0 | 0 | 0 | 6 [6–6] |

### 10,000 clients

100,000 deliveries/s offered.

| Adapter | Delivered/s | Delay p50 ms | Delay p99 ms | CPU % | CPU µs per delivery | Memory MiB | Missed | Repeated | Dropped | Failed publishes | Busiest load thread % |
|---|---|---|---|---|---|---|---|---|---|---|---|
| corten | 99957 [99732–100136] | 105.7 [92.1–116.2] | 252.4 [240.0–255.8] | 100 [100–100] | 10.00 [9.99–10.03] | 91 [91–91] | 0 | 0 | 0 | 0 | 24 [22–27] |
| aspnet | 49089 [46186–53091] | 4890.4 [4251.6–5618.6] | 10306.0 [9608.7–10927.6] | 100 [100–100] | 20.36 [18.83–21.64] | 290 [289–290] | 0 | 0 | 0 | 0 | 15 [15–16] |
| phoenix | 33366 [32705–34841] | 6543.5 [6202.1–6968.8] | 13330.8 [12943.7–13485.2] | 100 [100–100] | 29.93 [28.66–30.54] | 776 [774–785] | 0 | 0 | 0 | 0 | 13 [12–13] |
| gin | 99307 [98617–99673] | 253.5 [237.6–282.1] | 592.4 [508.0–1076.2] | 100 [100–100] | 10.07 [10.03–10.14] | 465 [463–466] | 0 | 0 | 0 | 0 | 16 [15–17] |
| drogon | 60578 [51202–74455] | 4942.6 [2696.1–5528.5] | 7890.3 [5086.7–9804.5] | 100 [100–100] | 16.44 [13.37–19.46] | 99 [99–99] | 0 | 0 | 0 | 0 | 33 [20–46] |
| leptos | 99832 [99705–99992] | 117.4 [113.4–124.1] | 283.9 [265.6–301.0] | 100 [100–100] | 10.01 [10.00–10.03] | 191 [191–191] | 0 | 0 | 0 | 0 | 20 [18–21] |

### Memory per connection

The growth from 1,000 to 10,000 clients, divided by the clients added.

| Adapter | KiB per connection |
|---|---|
| corten | 9.2 [9.2–9.2] |
| aspnet | 24.4 [24.3–24.6] |
| phoenix | 62.5 [62.3–63.7] |
| gin | 47.1 [46.9–47.3] |
| drogon | 9.8 [9.8–9.8] |
| leptos | 19.5 [19.5–19.5] |

### Every client reconnects at once

All 10,000 connections close together while messages continue, as when a deploy replaces the server. The process itself does not restart. A client is back when it has a message published after it went. Missed counts the messages each client never got: a plain stream has no way to ask for them, and Corten's feed resumes from where it stopped. An app that could not keep up with this many clients above starts this test already behind, so its time includes catching up.

| Adapter | Clients back | Half back ms | All back ms | Missed per client |
|---|---|---|---|---|
| corten | 10000 [10000–10000] | 1165 [1151–1257] | 2108 [2096–2163] | 0.0 [0.0–0.0] |
| aspnet | 10000 [10000–10000] | 3848 [3501–4160] | 5480 [4585–8802] | 3.5 [3.2–5.1] |
| phoenix | 10000 [10000–10000] | 15759 [14685–20803] | 28007 [21778–32662] | 63.4 [14.8–106.3] |
| gin | 10000 [10000–10000] | 2147 [1933–2207] | 3129 [2903–3483] | 12.5 [10.5–16.9] |
| drogon | 10000 [10000–10000] | 2094 [2075–2277] | 26133 [20174–28903] | 41.9 [37.8–59.6] |
| leptos | 10000 [10000–10000] | 1367 [1163–1457] | 2313 [2287–2329] | 13.8 [12.8–14.6] |
