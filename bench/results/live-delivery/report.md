# live-delivery

Measured commit: `60ecb29397a446f84837365905506401400633c6`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2027-01-02T05:07:07Z

Runner exit: 0

5 passes, each with a fresh container per app and a different app first. The app has one CPU and 1 GiB. 10 messages/s go to every client for 20 s. Figures are median [min–max] over the passes. One app is ahead of another only when their ranges do not overlap. A range covers one run on one host, so compare runs only on the same CPU model.

Delay is from when a message is published, or was due if the app held up the one before it, until a client has it. CPU is the whole container's, as a share of its one core. Missed, repeated, dropped and failed publishes are totals over the passes: messages a client never got, messages it got twice (not counted as delivered), connections that closed, and publishes the app did not accept. (4/5) means one pass of five failed or never got there. When the busiest load thread nears 100%, the load generator may be the limit, not the app.

### 1,000 clients

10,000 deliveries/s offered.

| Adapter | Delivered/s | Delay p50 ms | Delay p99 ms | CPU % | CPU µs per delivery | Memory MiB | Missed | Repeated | Dropped | Failed publishes | Busiest load thread % |
|---|---|---|---|---|---|---|---|---|---|---|---|
| corten | 9998 [9998–9999] | 6.6 [5.8–7.7] | 14.8 [14.0–14.9] | 13 [11–14] | 12.53 [10.61–14.29] | 13 [13–13] | 0 | 0 | 0 | 0 | 6 [5–6] |
| aspnet | 9998 [9998–9998] | 10.0 [9.8–11.1] | 25.9 [22.7–29.5] | 21 [21–25] | 21.09 [20.81–24.60] | 79 [78–79] | 0 | 0 | 0 | 0 | 5 [5–6] |
| phoenix | 9998 [9998–9999] | 10.8 [9.5–13.4] | 27.8 [24.9–28.2] | 22 [20–28] | 22.17 [19.59–27.52] | 228 [228–229] | 0 | 0 | 0 | 0 | 6 [6–8] |
| gin | 9999 [9999–9999] | 9.2 [8.2–9.9] | 20.6 [20.0–22.1] | 17 [15–18] | 16.98 [15.00–18.23] | 54 [53–54] | 0 | 0 | 0 | 0 | 6 [5–6] |
| drogon | 9999 [9998–9999] | 6.7 [6.0–7.0] | 14.6 [14.4–14.7] | 13 [12–13] | 13.00 [11.61–13.33] | 15 [15–15] | 0 | 0 | 0 | 0 | 5 [5–6] |
| leptos | 9999 [9998–9999] | 7.9 [6.3–8.2] | 16.6 [16.0–17.4] | 15 [12–16] | 14.94 [11.67–15.57] | 23 [23–23] | 0 | 0 | 0 | 0 | 5 [5–6] |

### 10,000 clients

100,000 deliveries/s offered.

| Adapter | Delivered/s | Delay p50 ms | Delay p99 ms | CPU % | CPU µs per delivery | Memory MiB | Missed | Repeated | Dropped | Failed publishes | Busiest load thread % |
|---|---|---|---|---|---|---|---|---|---|---|---|
| corten | 99950 [99820–100039] | 80.8 [76.0–90.7] | 183.8 [181.2–228.0] | 100 [100–100] | 10.00 [10.00–10.02] | 115 [115–115] | 0 | 0 | 0 | 0 | 39 [29–42] |
| aspnet | 56110 [51720–57138] | 4581.2 [4343.4–5171.0] | 8953.4 [8714.7–9794.8] | 100 [100–100] | 17.81 [17.49–19.32] | 314 [313–314] | 0 | 0 | 0 | 0 | 17 [15–18] |
| phoenix | 35139 [30988–36439] | 6169.4 [5124.8–6608.0] | 13016.9 [12636.0–13644.8] | 100 [100–100] | 28.44 [27.42–32.24] | 709 [701–713] | 0 | 0 | 0 | 0 | 14 [12–14] |
| gin | 99571 [98709–100226] | 231.3 [222.4–235.0] | 493.9 [469.9–498.8] | 100 [100–100] | 10.04 [9.97–10.13] | 491 [489–492] | 0 | 0 | 0 | 0 | 16 [15–18] |
| drogon | 72228 [64975–73449] | 2280.4 [1293.9–4633.3] | 5528.7 [5339.6–7045.2] | 100 [100–100] | 13.78 [13.56–15.33] | 122 [122–122] | 0 | 0 | 0 | 0 | 44 [34–45] |
| leptos | 99774 [99652–99967] | 87.8 [84.5–103.9] | 257.9 [241.0–263.5] | 100 [100–100] | 10.02 [10.00–10.03] | 215 [215–215] | 0 | 0 | 0 | 0 | 33 [24–36] |

### Memory per connection

The growth from 1,000 to 10,000 clients, divided by the clients added.

| Adapter | KiB per connection |
|---|---|
| corten | 11.5 [11.5–11.6] |
| aspnet | 26.8 [26.7–26.8] |
| phoenix | 54.7 [53.8–55.1] |
| gin | 49.8 [49.5–49.9] |
| drogon | 12.1 [12.1–12.2] |
| leptos | 21.8 [21.8–21.9] |

### Every client reconnects at once

All 10,000 connections close together while messages continue, as when a deploy replaces the server. The process itself does not restart. A client is back when it has a message published after it went. Missed counts the messages each client never got: a plain stream has no way to ask for them, and Corten's feed resumes from where it stopped. An app that could not keep up with this many clients above starts this test already behind, so its time includes catching up.

| Adapter | Clients back | Half back ms | All back ms | Missed per client |
|---|---|---|---|---|
| corten | 10000 [10000–10000] | 1152 [1046–1168] | 1996 [1862–2095] | 0.0 [0.0–0.0] |
| aspnet | 10000 [10000–10000] | 4065 [3769–4512] | 5282 [4104–5618] | 4.1 [1.9–5.4] |
| phoenix | 10000 [10000–10000] | 17040 [13735–19077] | 26004 [20623–36456] | 50.7 [23.9–107.2] |
| gin | 10000 [10000–10000] | 1902 [1882–2017] | 3159 [2747–3390] | 11.2 [6.8–19.4] |
| drogon | 10000 [10000–10000] | 1790 [1591–1894] | 15252 [12360–26538] | 32.9 [30.0–47.2] |
| leptos | 10000 [10000–10000] | 1345 [1284–1364] | 2249 [2149–2349] | 13.2 [12.8–13.5] |
