# live-delivery

Measured commit: `59e7abfc65a6ee1f1b3af3f6f40abcc31caf5404`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-26T05:06:19Z

Runner exit: 0

5 passes, each with a fresh container per app and a different app first. The app has one CPU and 1 GiB. 10 messages/s go to every client for 20 s. Figures are median [min–max] over the passes. One app is ahead of another only when their ranges do not overlap. A range covers one run on one host, so compare runs only on the same CPU model.

Delay is from when a message is published, or was due if the app held up the one before it, until a client has it. CPU is the whole container's, as a share of its one core. Missed, repeated, dropped and failed publishes are totals over the passes: messages a client never got, messages it got twice (not counted as delivered), connections that closed, and publishes the app did not accept. (4/5) means one pass of five failed or never got there. When the busiest load thread nears 100%, the load generator may be the limit, not the app.

### 1,000 clients

10,000 deliveries/s offered.

| Adapter | Delivered/s | Delay p50 ms | Delay p99 ms | CPU % | CPU µs per delivery | Memory MiB | Missed | Repeated | Dropped | Failed publishes | Busiest load thread % |
|---|---|---|---|---|---|---|---|---|---|---|---|
| corten | 9998 [9998–9999] | 9.1 [8.8–9.6] | 19.0 [18.9–19.2] | 17 [16–18] | 16.78 [16.13–17.63] | 10 [10–10] | 0 | 0 | 0 | 0 | 6 [6–7] |
| aspnet | 9998 [9998–9999] | 15.9 [15.6–16.6] | 38.9 [34.2–44.8] | 31 [30–32] | 31.12 [30.43–32.25] | 76 [75–76] | 0 | 0 | 0 | 0 | 6 [6–6] |
| phoenix | 9998 [9998–9999] | 14.8 [13.4–15.1] | 34.0 [32.5–35.1] | 31 [28–32] | 30.80 [27.68–31.87] | 226 [225–227] | 0 | 0 | 0 | 0 | 7 [6–7] |
| gin | 9998 [9998–9999] | 12.2 [11.7–12.8] | 26.1 [25.3–26.4] | 22 [21–23] | 21.87 [20.71–23.22] | 51 [51–51] | 0 | 0 | 0 | 0 | 6 [6–6] |
| drogon | 9998 [9998–9998] | 8.4 [8.1–8.6] | 18.1 [18.0–18.2] | 16 [16–16] | 16.08 [15.56–16.48] | 12 [12–13] | 0 | 0 | 0 | 0 | 6 [6–6] |
| leptos | 9998 [9998–9998] | 10.1 [9.8–10.6] | 21.4 [21.3–21.6] | 19 [18–20] | 18.66 [18.12–19.70] | 20 [20–20] | 0 | 0 | 0 | 0 | 6 [6–6] |

### 10,000 clients

100,000 deliveries/s offered.

| Adapter | Delivered/s | Delay p50 ms | Delay p99 ms | CPU % | CPU µs per delivery | Memory MiB | Missed | Repeated | Dropped | Failed publishes | Busiest load thread % |
|---|---|---|---|---|---|---|---|---|---|---|---|
| corten | 99865 [99786–99947] | 115.6 [103.5–121.8] | 255.4 [248.7–259.1] | 100 [100–100] | 10.01 [10.00–10.02] | 91 [91–91] | 0 | 0 | 0 | 0 | 22 [21–24] |
| aspnet | 44587 [43650–44860] | 5734.9 [5415.8–6234.8] | 11274.8 [11227.4–11504.0] | 100 [100–100] | 22.42 [22.28–22.90] | 289 [289–290] | 0 | 0 | 0 | 0 | 15 [15–16] |
| phoenix | 29614 [26244–31363] | 6726.9 [6511.8–7692.8] | 14159.4 [13644.4–14748.3] | 100 [100–100] | 33.73 [31.85–38.06] | 770 [769–779] | 0 | 0 | 0 | 0 | 12 [12–13] |
| gin | 99604 [98961–100995] | 293.9 [276.1–333.2] | 687.5 [589.9–839.7] | 100 [100–100] | 10.03 [9.90–10.10] | 466 [464–467] | 0 | 0 | 0 | 0 | 16 [15–17] |
| drogon | 51207 [45068–62427] | 5318.7 [3319.4–5642.2] | 9795.3 [7476.6–11015.9] | 100 [100–100] | 19.46 [15.95–22.12] | 99 [99–99] | 0 | 0 | 0 | 0 | 19 [18–38] |
| leptos | 99872 [99682–100121] | 127.5 [122.6–138.4] | 296.0 [284.4–303.8] | 100 [100–100] | 10.01 [9.98–10.03] | 191 [191–191] | 0 | 0 | 0 | 0 | 18 [17–18] |

### Memory per connection

The growth from 1,000 to 10,000 clients, divided by the clients added.

| Adapter | KiB per connection |
|---|---|
| corten | 9.2 [9.2–9.2] |
| aspnet | 24.3 [24.3–24.4] |
| phoenix | 61.9 [61.7–62.8] |
| gin | 47.2 [47.0–47.4] |
| drogon | 9.8 [9.8–9.8] |
| leptos | 19.5 [19.5–19.5] |

### Every client reconnects at once

All 10,000 connections close together while messages continue, as when a deploy replaces the server. The process itself does not restart. A client is back when it has a message published after it went. Missed counts the messages each client never got: a plain stream has no way to ask for them, and Corten's feed resumes from where it stopped. An app that could not keep up with this many clients above starts this test already behind, so its time includes catching up.

| Adapter | Clients back | Half back ms | All back ms | Missed per client |
|---|---|---|---|---|
| corten | 10000 [10000–10000] | 1172 [1167–1260] | 2078 [2025–2210] | 0.0 [0.0–0.0] |
| aspnet | 10000 [10000–10000] | 4056 [3509–4632] | 5577 [4729–5879] | 3.4 [3.2–4.1] |
| phoenix | 10000 [10000–10000] | 19352 [18065–23557] | 39055 [26146–46707] | 57.9 [42.3–82.6] |
| gin | 10000 [10000–10000] | 2192 [1965–2283] | 3408 [3370–3552] | 12.4 [4.4–14.5] |
| drogon | 10000 [10000–10000] | 2589 [2182–2682] | 38897 [32944–51643] | 72.2 [60.7–86.9] |
| leptos | 10000 [10000–10000] | 1363 [1355–1392] | 2416 [2280–3271] | 13.5 [13.3–14.5] |
