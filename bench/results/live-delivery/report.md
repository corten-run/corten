# live-delivery

Measured commit: `ba28a7d6c1c4fb02175d79f06b747e97a969ad1f`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-22T17:16:29Z

Runner exit: 0

5 passes, each with a fresh container per app and a different app first. The app has one CPU and 1 GiB. 10 messages/s go to every client for 20 s. Figures are median [min–max] over the passes. One app is ahead of another only when their ranges do not overlap. A range covers one run on one host, so compare runs only on the same CPU model.

Delay is from when a message is published, or was due if the app held up the one before it, until a client has it. CPU is the whole container's, as a share of its one core. Missed, repeated, dropped and failed publishes are totals over the passes: messages a client never got, messages it got twice (not counted as delivered), connections that closed, and publishes the app did not accept. (4/5) means one pass of five failed or never got there. When the busiest load thread nears 100%, the load generator may be the limit, not the app.

### 1,000 clients

10,000 deliveries/s offered.

| Adapter | Delivered/s | Delay p50 ms | Delay p99 ms | CPU % | CPU µs per delivery | Memory MiB | Missed | Repeated | Dropped | Failed publishes | Busiest load thread % |
|---|---|---|---|---|---|---|---|---|---|---|---|
| corten | 9998 [9998–9999] | 9.1 [8.9–9.5] | 19.3 [19.1–19.4] | 17 [16–18] | 16.90 [16.38–17.56] | 10 [10–10] | 0 | 0 | 0 | 0 | 6 [6–7] |
| aspnet | 9998 [9998–9998] | 16.3 [15.4–17.9] | 35.9 [35.0–38.8] | 31 [28–33] | 30.64 [28.01–33.21] | 75 [73–76] | 0 | 0 | 0 | 0 | 6 [6–7] |
| phoenix | 9998 [9998–9999] | 14.2 [13.7–15.0] | 33.6 [32.3–34.6] | 29 [28–31] | 29.16 [28.30–31.06] | 226 [226–227] | 0 | 0 | 0 | 0 | 7 [6–7] |
| gin | 9998 [9998–9999] | 12.2 [10.7–13.1] | 25.1 [22.4–25.5] | 22 [19–23] | 21.99 [18.68–23.49] | 51 [50–51] | 0 | 0 | 0 | 0 | 6 [6–7] |
| drogon | 9998 [9998–9999] | 8.1 [7.8–8.3] | 17.9 [17.7–18.0] | 16 [15–16] | 15.51 [14.84–15.92] | 12 [12–12] | 0 | 0 | 0 | 0 | 6 [6–6] |
| leptos | 9998 [9998–9998] | 10.0 [9.6–10.6] | 21.1 [20.7–21.4] | 19 [18–20] | 18.65 [17.57–19.62] | 20 [20–20] | 0 | 0 | 0 | 0 | 6 [6–6] |

### 10,000 clients

100,000 deliveries/s offered.

| Adapter | Delivered/s | Delay p50 ms | Delay p99 ms | CPU % | CPU µs per delivery | Memory MiB | Missed | Repeated | Dropped | Failed publishes | Busiest load thread % |
|---|---|---|---|---|---|---|---|---|---|---|---|
| corten | 99949 [99788–100049] | 110.6 [108.0–117.5] | 254.5 [244.8–258.1] | 100 [100–100] | 10.00 [9.99–10.02] | 91 [91–91] | 0 | 0 | 0 | 0 | 22 [21–23] |
| aspnet | 47455 [42201–50041] | 5509.9 [5189.0–5772.3] | 10784.2 [10240.3–11866.4] | 100 [100–100] | 21.06 [19.97–23.69] | 289 [289–290] | 0 | 0 | 0 | 0 | 16 [16–17] |
| phoenix | 32304 [30151–33209] | 7023.2 [6323.2–7251.4] | 13584.0 [13372.4–14041.9] | 100 [100–100] | 30.92 [30.08–33.12] | 778 [776–786] | 0 | 0 | 0 | 0 | 12 [12–13] |
| gin | 99447 [98732–99664] | 275.8 [260.7–294.8] | 591.3 [538.4–1328.8] | 100 [100–100] | 10.05 [10.03–10.13] | 465 [464–471] | 0 | 0 | 0 | 0 | 17 [16–17] |
| drogon | 53113 [49937–55531] | 5366.7 [4338.5–6140.4] | 9359.1 [8932.1–10014.0] | 100 [100–100] | 18.75 [17.94–19.95] | 99 [99–99] | 0 | 0 | 0 | 0 | 21 [20–26] |
| leptos | 99901 [99737–100031] | 127.6 [112.4–129.2] | 290.8 [266.4–296.4] | 100 [100–100] | 10.01 [9.99–10.02] | 191 [191–191] | 0 | 0 | 0 | 0 | 20 [19–21] |

### Memory per connection

The growth from 1,000 to 10,000 clients, divided by the clients added.

| Adapter | KiB per connection |
|---|---|
| corten | 9.2 [9.2–9.2] |
| aspnet | 24.3 [24.3–24.6] |
| phoenix | 62.7 [62.6–63.7] |
| gin | 47.2 [47.0–47.8] |
| drogon | 9.8 [9.8–9.8] |
| leptos | 19.5 [19.5–19.5] |

### Every client reconnects at once

All 10,000 connections close together while messages continue, as when a deploy replaces the server. The process itself does not restart. A client is back when it has a message published after it went. Missed counts the messages each client never got: a plain stream has no way to ask for them, and Corten's feed resumes from where it stopped. An app that could not keep up with this many clients above starts this test already behind, so its time includes catching up.

| Adapter | Clients back | Half back ms | All back ms | Missed per client |
|---|---|---|---|---|
| corten | 10000 [10000–10000] | 1160 [1068–1285] | 2107 [1945–2219] | 0.0 [0.0–0.0] |
| aspnet | 10000 [10000–10000] | 4237 [4083–4647] | 5479 [4808–6455] | 3.3 [3.0–5.9] |
| phoenix | 10000 [10000–10000] | 17081 [16748–25946] | 36671 [27451–43659] | 46.6 [23.8–137.2] |
| gin | 10000 [10000–10000] | 2036 [1909–2292] | 3133 [2910–3313] | 10.6 [9.0–18.9] |
| drogon | 10000 [10000–10000] | 2290 [2175–2374] | 27775 [19077–44135] | 51.4 [45.6–69.8] |
| leptos | 10000 [10000–10000] | 1343 [1312–1510] | 2387 [2201–2615] | 13.9 [12.8–15.0] |
